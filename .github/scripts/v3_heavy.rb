#!/usr/bin/env ruby
# frozen_string_literal: true

# Starts the workflows with macOS or Windows jobs on v3, at most once an hour each, instead of on
# every push (.github/workflows/v3-heavy.yml). A push to v3 runs this; for each workflow below it
# looks at that workflow's last manual run on v3 (`workflow_dispatch`, the event this script
# starts it with):
#
#   still waiting or running                      not started again (one at a time)
#   started less than an hour ago                 not started (the next push after the hour does)
#   v3 changed none of its sources since then     not started
#   otherwise, or no such run yet                 started on v3 (`gh api .../dispatches`)
#
# Its sources are the paths that started it on every push before, kept in .github/v3-heavy.yml.
# Standard library and `gh` only.
#
#   ruby .github/scripts/v3_heavy.rb [--dry-run]     from the repository; GH_TOKEN and REPO set
#   ruby .github/scripts/v3_heavy.rb --check         the list (workflow-rules runs it): each one
#                                                    listed can be started by hand and, but for
#                                                    ci-pr-full, does not start on push to v3

require "json"
require "open3"
require "psych"
require "time"

HEAVY = Psych.load_file(".github/v3-heavy.yml").freeze
EVERY = 3600
# It keeps its push trigger, with its macOS and Windows jobs left out on push.
ON_PUSH = %w[ci-pr-full].freeze

# GitHub's path filter: `*` stays inside one path segment, `**` crosses them.
def glob(pattern)
  source = pattern.gsub(%r{\*\*/|\*\*|\*|\?|[^*?]+}) do |part|
    case part
    when "**/" then "(?:.*/)?"
    when "**" then ".*"
    when "*" then "[^/]*"
    when "?" then "[^/]"
    else Regexp.escape(part)
    end
  end
  /\A#{source}\z/
end

def sources(name)
  HEAVY.fetch(name).map(&:to_s).reject { |p| p.start_with?("!") }.map { |p| glob(p) }
end

def triggers(name)
  doc = Psych.load_file(".github/workflows/#{name}.yml")
  on = doc[true] || doc["on"]
  case on
  when Hash then on
  when Array then on.to_h { |e| [e, nil] }
  else { on => nil }
  end
end

if ARGV == ["--check"]
  bad = HEAVY.flat_map do |name, paths|
    next ["#{name}: no such workflow"] unless File.exist?(".github/workflows/#{name}.yml")

    on = triggers(name)
    [("#{name}: no workflow_dispatch trigger" unless on.key?("workflow_dispatch")),
     ("#{name}: still starts on push" if on.key?("push") && !ON_PUSH.include?(name)),
     ("#{name}: no paths" unless paths.is_a?(Array) && !paths.empty?)].compact
  end
  # A workflow on push to v3 with a macOS or Windows job belongs on the list (faustian-listen,
  # one macOS job on its own helper's rare changes, stays on push).
  Dir[".github/workflows/*.yml"].sort.each do |path|
    name = File.basename(path, ".yml")
    next if HEAVY.key?(name) || name == "faustian-listen"

    push = triggers(name)["push"]
    next unless push.is_a?(Hash) && push["branches"].to_a.include?("v3")

    text = File.read(path).lines.reject { |l| l.strip.start_with?("#") }.join
    bad << "#{name}: macOS or Windows on push to v3; add it to .github/v3-heavy.yml" if text =~ /runs-on:.*(macos|windows)|(macos|windows)-[0-9]/i
  end
  bad.each { |b| puts b }
  puts "#{HEAVY.size} workflows started on v3 by v3-heavy, #{bad.size} finding#{'s' unless bad.size == 1}"
  exit(bad.empty? ? 0 : 1)
end

def gh(*args)
  out, err, status = Open3.capture3("gh", "api", *args)
  raise "gh api #{args.join(' ')}: #{err.strip}" unless status.success?

  out
end

def changed(since)
  out, status = Open3.capture2("git", "diff", "--name-only", since, "HEAD")
  status.success? ? out.split("\n") : nil
end

repo = ENV.fetch("REPO")
dry = ARGV == ["--dry-run"]
now = Time.now.utc
failed = false
HEAVY.each_key do |name|
  runs = JSON.parse(gh("-X", "GET", "repos/#{repo}/actions/workflows/#{name}.yml/runs",
                       "-f", "event=workflow_dispatch", "-f", "branch=v3", "-f", "per_page=20"))["workflow_runs"]
  open = runs.find { |r| r["status"] != "completed" }
  last = runs.first
  # What v3 is compared with: the newest run that was not cancelled (a cancelled one tested nothing).
  tested = runs.find { |r| r["status"] == "completed" && r["conclusion"] != "cancelled" }
  why =
    if open
      "skip: run #{open['id']} is #{open['status']}"
    elsif last && now - Time.parse(last["created_at"]) < EVERY
      "skip: started at #{last['created_at']}, less than an hour ago"
    elsif tested && (files = changed(tested["head_sha"])) && files.none? { |f| sources(name).any? { |m| m.match?(f) } }
      "skip: none of its sources changed since #{tested['head_sha'][0, 8]}"
    end
  if why
    puts "#{name}: #{why}"
    next
  end
  if dry
    puts "#{name}: would start"
    next
  end
  begin
    gh("-X", "POST", "repos/#{repo}/actions/workflows/#{name}.yml/dispatches", "-f", "ref=v3")
    puts "#{name}: started"
  rescue RuntimeError => e
    warn "#{name}: #{e.message}"
    failed = true
  end
end
exit(failed ? 1 : 0)
