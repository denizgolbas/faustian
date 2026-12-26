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
# Before that: when the last run ended with a job GitHub found no machine for (no runner, no
# step), that run's failed and cancelled jobs are run again at once, up to twice.
#
# Its sources are the paths that started it on every push before, kept in .github/v3-heavy.yml.
#
# First it tidies the queue: a pull request's run that is still waiting or running is cancelled
# when its commit is no open pull request's head (the pull request was merged or closed, or got
# a newer head). Merges come every few minutes and most such runs would only hold up the rest.
# Standard library and `gh` only.
#
#   ruby .github/scripts/v3_heavy.rb [--dry-run]     from the repository; GH_TOKEN and REPO set
#   ruby .github/scripts/v3_heavy.rb --check         the list (workflow-rules runs it): each one
#                                                    listed can be started by hand and does not
#                                                    start on push to v3

require "json"
require "open3"
require "psych"
require "time"

HEAVY = Psych.load_file(".github/v3-heavy.yml").freeze
EVERY = 3600
# How often a run whose job got no machine is run again (its first attempt and two more).
RERUNS = 2
# Those that also start on push to v3 (none: a run on v3 is only started here).
ON_PUSH = %w[].freeze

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

# The pull requests' runs first: listed before the open heads, so a pull request opened meanwhile
# is among those heads.
waiting = %w[queued pending waiting requested in_progress].flat_map do |status|
  gh("-X", "GET", "repos/#{repo}/actions/runs", "--paginate", "-f", "event=pull_request",
     "-f", "status=#{status}", "-f", "per_page=100", "-q", ".workflow_runs[] | [.id, .head_sha] | @tsv").split("\n")
end
heads = gh("-X", "GET", "repos/#{repo}/pulls", "--paginate", "-f", "state=open", "-f", "per_page=100",
           "-q", ".[].head.sha").split("\n")
stale = waiting.map { |l| l.split("\t") }.reject { |_, sha| heads.include?(sha) }.map(&:first).uniq
gone = stale.count do |id|
  next true if dry

  gh("-X", "POST", "repos/#{repo}/actions/runs/#{id}/cancel")
  true
rescue RuntimeError
  false # it ended meanwhile
end
puts "tidy: #{gone} of #{waiting.size} pull request runs #{dry ? 'would be' : ''} cancelled (no open head)".squeeze(" ")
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
  # A job GitHub found no machine for ends "cancelled" with no runner and no step ("The job was
  # not acquired by Runner of type hosted even after multiple attempts", mostly macOS arm64 when
  # GitHub is short of them). That system tested nothing, so its run is run again: the failed and
  # cancelled jobs, at once and not after the hour, at most RERUNS times. Such a run ends
  # "failure"; a run someone cancelled ends "cancelled" and is left alone.
  if !open && last && last["status"] == "completed" && last["conclusion"] == "failure" &&
     last["run_attempt"].to_i <= RERUNS
    jobs = JSON.parse(gh("-X", "GET", "repos/#{repo}/actions/runs/#{last['id']}/jobs", "-f", "per_page=100"))["jobs"]
    unacquired = jobs.select { |j| j["conclusion"] == "cancelled" && j["runner_name"].to_s.empty? && j["steps"].to_a.empty? }
    unless unacquired.empty?
      names = unacquired.map { |j| j["name"] }.join(", ")
      if dry
        puts "#{name}: would run #{last['id']} again (no machine for #{names})"
        next
      end
      begin
        gh("-X", "POST", "repos/#{repo}/actions/runs/#{last['id']}/rerun-failed-jobs")
        puts "#{name}: run #{last['id']} again (no machine for #{names})"
      rescue RuntimeError => e
        warn "#{name}: #{e.message}"
        failed = true
      end
      next
    end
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
