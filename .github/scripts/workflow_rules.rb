#!/usr/bin/env ruby
# frozen_string_literal: true

# Rules every file in .github/workflows must keep (plan/13, "hızlandırma kuralları"; PRs #149 and
# the one that added this file). Standard library only.
#
#   ruby .github/scripts/workflow_rules.rb .github/workflows/*.yml   check the given files
#   ruby .github/scripts/workflow_rules.rb --self-test               planted faults must be found
#
# duplicate-key   no mapping has the same key twice (GitHub rejects the file; a merge of two
#                 branches that each add a block is how it happens)
# concurrency     a workflow with a pull_request trigger has a concurrency block whose group is
#                 "<name>-${{ github.event_name == 'pull_request' && github.ref || github.run_id }}"
#                 and cancel-in-progress true (on pull_request at least); no workflow that starts on push or pull_request
#                 keys a cancelling group on the ref alone (a second merge would cancel the first)
# macos-on-pr     no job can get a macOS runner on pull_request: a macOS label is only allowed in
#                 the branch of an expression that pull_request does not take (the event test
#                 may name pull_request or another event), or in a job whose `if:` is false on
#                 pull_request
# permissions     top-level permissions give `contents: read` and nothing but read; a workflow
#                 with a pull_request trigger grants no write permission in any job
# pr-paths        a pull_request trigger has `paths`, and outside the workspace-wide checks it
#                 lists no catch-all (Cargo.lock, root Cargo.toml, rust-toolchain.toml, …): a
#                 pull request starts only the workflows of the parts it touches
# pr-coverage     when the whole directory is checked: each of those root files, and
#                 .cargo/config.toml and .gitattributes, is in the pull_request paths of at
#                 least one workflow, so no pull request that changes one of them starts nothing

require "psych"
require "tmpdir"

RULE = "github.event_name == 'pull_request' && github.ref || github.run_id"
# The workspace-wide checks: the only workflows that may see every Cargo.lock change on a pull
# request: the two CI lanes, and the start-time smoke that compares the PR's head with its base
# (plan/09, T-1.8) and so has to see every crate.
WORKSPACE_WIDE = %w[ci-pr-fast ci-pr-full perf-t1-smoke].freeze
# A catch-all file that is one workflow's own source: deny.yml compares every stand-alone
# workspace's deny.toml with the root one.
OWN_FILE = { "deny" => %w[deny.toml] }.freeze
# Files that almost every Rust pull request touches or that belong to the whole workspace. A
# pull_request path pattern that matches one of them is a catch-all; so is one pattern that
# matches files of two different crates.
CATCH_ALL = %w[Cargo.lock Cargo.toml rust-toolchain.toml deny.toml].freeze
ANY_CRATE = %w[crates/workflow-rules-probe-a/src/lib.rs crates/workflow-rules-probe-b/tests/it.rs].freeze
# Root files that some workflow must still see on a pull request: a pull request that changes only
# one of them has to start something.
MUST_BE_SEEN = (CATCH_ALL + %w[.cargo/config.toml .gitattributes]).freeze
IS_PR = "github.event_name == 'pull_request'"
# A test on the event that is false on pull_request (`!= 'pull_request'`, `== 'push'`, …) and one
# that is true on it (`== 'pull_request'`, `!= 'push'`, …).
OTHER_EVENT = "'(?!pull_request')[a-z_]+'"
FALSE_ON_PR = /github\.event_name\s*(?:!=\s*'pull_request'|==\s*#{OTHER_EVENT})/
TRUE_ON_PR = /github\.event_name\s*(?:==\s*'pull_request'|!=\s*#{OTHER_EVENT})/
LITERAL = "'(?:[^']|'')+'"

Finding = Struct.new(:file, :rule, :message) do
  def to_s = "#{file}: [#{rule}] #{message}"
end

def duplicate_keys(node, path = [], found = [])
  case node
  when Psych::Nodes::Mapping
    seen = {}
    node.children.each_slice(2) do |key, value|
      name = key.respond_to?(:value) ? key.value : key.class.name
      if seen[name]
        where = path.empty? ? "top level" : path.join(".")
        found << "key '#{name}' twice at #{where} (lines #{seen[name]} and #{key.start_line + 1})"
      end
      seen[name] ||= key.start_line + 1
      duplicate_keys(value, path + [name], found)
    end
  when Psych::Nodes::Sequence, Psych::Nodes::Document, Psych::Nodes::Stream
    node.children.each { |child| duplicate_keys(child, path, found) }
  end
  found
end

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

# What makes `pattern` a catch-all, or nil.
def catch_all(pattern)
  return nil if pattern.start_with?("!")

  matcher = glob(pattern)
  CATCH_ALL.find { |file| matcher.match?(file) } || (ANY_CRATE.all? { |file| matcher.match?(file) } ? "every crate" : nil)
end

def strings(value, out = [])
  case value
  when String then out << value
  when Array then value.each { |v| strings(v, out) }
  when Hash then value.each_value { |v| strings(v, out) }
  end
  out
end

# True when no macOS label in `text` can reach a pull_request run.
def macos_guarded?(text)
  return true unless text =~ /macos/i
  return false unless text.include?("${{")

  literals = []
  text.scan(/'((?:[^']|'')*)'/) { literals << [Regexp.last_match(1), Regexp.last_match.begin(0)] }
  # A macOS label outside every quoted literal of the expression is not guarded.
  return false if text.gsub(/'(?:[^']|'')*'/, "") =~ /macos/i

  literals.all? do |literal, start|
    next true unless literal =~ /macos/i

    before = text[0...start]
    # <false on pull_request> && '<macOS>'            (the literal may sit in fromJSON(...))
    next true if before =~ /#{FALSE_ON_PR}\s*&&\s*(?:fromJSON\(\s*)?\z/

    # <true on pull_request> && '<not empty>' || '<macOS>': pull_request takes the first literal
    # (checked on its own turn). An empty first literal is false and would fall through to this.
    before.match?(/#{TRUE_ON_PR}\s*&&\s*(?:fromJSON\(\s*)?#{LITERAL}\s*\)?\s*\|\|\s*(?:fromJSON\(\s*)?\z/)
  end
end

def triggers(doc)
  on = doc.key?(true) ? doc[true] : doc["on"]
  case on
  when Hash then on
  when Array then on.to_h { |e| [e, nil] }
  when String then { on => nil }
  else {}
  end
end

def check_file(path)
  name = File.basename(path, ".*")
  findings = []
  add = ->(rule, message) { findings << Finding.new(path, rule, message) }

  begin
    tree = Psych.parse_file(path)
  rescue Psych::SyntaxError => e
    return [Finding.new(path, "yaml", e.message)]
  end
  duplicate_keys(tree).each { |m| add.call("duplicate-key", m) }
  doc = tree.to_ruby
  return findings + [Finding.new(path, "yaml", "not a mapping")] unless doc.is_a?(Hash)

  on = triggers(doc)
  pr = on.key?("pull_request")
  push = on.key?("push")

  # concurrency
  conc = doc["concurrency"]
  group = conc.is_a?(Hash) ? conc["group"].to_s : conc.to_s
  cancel = conc.is_a?(Hash) ? conc["cancel-in-progress"] : nil
  # `true`, or an expression that is true on pull_request.
  cancels_pr = cancel == true || cancel.to_s.include?(IS_PR)
  cancels = cancel == true || cancel.is_a?(String)
  if pr
    if conc.nil?
      add.call("concurrency", "pull_request trigger without a concurrency block")
    elsif !group.include?(RULE)
      add.call("concurrency", "group '#{group}' is not '<name>-${{ #{RULE} }}'")
    elsif !cancels_pr
      add.call("concurrency", "cancel-in-progress is not true on pull_request")
    end
  elsif push && cancels && group.sub(RULE, "") =~ /github\.(ref|ref_name|head_ref|sha)\b/
    add.call("concurrency", "group '#{group}' cancels by ref on push; use '<name>-${{ #{RULE} }}'")
  end

  # permissions
  top = doc["permissions"]
  unless top.is_a?(Hash) && top["contents"] == "read" && top.values.all? { |v| %w[read none].include?(v.to_s) }
    add.call("permissions", "top-level permissions are #{top.inspect}: they must give contents: read and no write")
  end
  jobs = doc["jobs"].is_a?(Hash) ? doc["jobs"] : {}
  if pr
    jobs.each do |id, job|
      perms = job.is_a?(Hash) ? job["permissions"] : nil
      writes = perms.is_a?(Hash) ? perms.select { |_, v| v.to_s == "write" }.keys : []
      writes = ["write-all"] if perms.to_s == "write-all"
      add.call("permissions", "job '#{id}' grants #{writes.join(', ')}: write in a pull_request workflow") unless writes.empty?
    end
  end

  return findings unless pr

  # macos-on-pr
  jobs.each do |id, job|
    next unless job.is_a?(Hash)
    # An `if:` that is false on pull_request, with no `||` that could still let it through.
    condition = job["if"].to_s
    next if condition =~ FALSE_ON_PR && !condition.include?("||")

    texts = strings(job["runs-on"]) + strings(job["strategy"])
    texts += strings(job["with"]) if job["uses"]
    texts.reject { |t| macos_guarded?(t) }.uniq.each do |t|
      add.call("macos-on-pr", "job '#{id}' can get a macOS runner on pull_request: #{t.strip[0, 120]}")
    end
  end

  # pr-paths
  pr_trigger = on["pull_request"]
  paths = pr_trigger.is_a?(Hash) ? pr_trigger["paths"] : nil
  if !paths.is_a?(Array) || paths.empty?
    add.call("pr-paths", "pull_request trigger without paths")
  elsif !WORKSPACE_WIDE.include?(name)
    paths.map(&:to_s).each do |entry|
      what = catch_all(entry) or next
      next if OWN_FILE.fetch(name, []).include?(what)

      add.call("pr-paths", "pull_request path '#{entry}' matches #{what}; only the workspace-wide " \
                           "checks (#{WORKSPACE_WIDE.join(', ')}) may")
    end
  end
  findings
end

# The root files that no pull_request trigger among `paths` (workflow files) would see. Only asked
# when the set holds a workspace-wide check, that is, when it is the whole directory.
def uncovered(paths)
  return [] unless paths.any? { |p| WORKSPACE_WIDE.include?(File.basename(p, ".*")) }

  patterns = paths.flat_map do |path|
    doc = Psych.parse_file(path).to_ruby
    trigger = doc.is_a?(Hash) ? triggers(doc)["pull_request"] : nil
    list = trigger.is_a?(Hash) ? trigger["paths"] : nil
    list.is_a?(Array) ? list.map(&:to_s).reject { |e| e.start_with?("!") }.map { |e| glob(e) } : []
  rescue Psych::SyntaxError
    []
  end
  MUST_BE_SEEN.reject { |file| patterns.any? { |m| m.match?(file) } }.map do |file|
    Finding.new(File.dirname(paths.first), "pr-coverage", "no workflow starts on a pull request that changes only '#{file}'")
  end
end

GOOD = <<~YAML
  name: good
  on:
    push:
      branches: [v3]
      paths: ["Cargo.lock", "crates/good/**", ".github/workflows/good.yml"]
    pull_request:
      paths: ["crates/good/**", ".github/workflows/good.yml"]
    workflow_dispatch:
  permissions:
    contents: read
  concurrency:
    group: good-${{ github.event_name == 'pull_request' && github.ref || github.run_id }}
    cancel-in-progress: true
  jobs:
    test:
      runs-on: ${{ matrix.os }}
      strategy:
        matrix:
          os: ${{ fromJSON(github.event_name == 'pull_request' && '["ubuntu-24.04"]' || '["macos-15", "ubuntu-24.04"]') }}
      steps:
        - run: "true"
    include-form:
      runs-on: ${{ matrix.runner }}
      strategy:
        matrix:
          include: >-
            ${{ fromJSON(format('[{0}{1}]',
            github.event_name != 'pull_request' && '{"runner":"macos-15"},' || '',
            '{"runner":"ubuntu-24.04"}')) }}
      steps:
        - run: "true"
    push-only:
      if: github.event_name != 'pull_request'
      runs-on: macos-15
      permissions:
        contents: read
      steps:
        - run: "true"
YAML

# [label, expected rule, text to replace in GOOD, replacement]
FAULTS = [
  ["second concurrency block", "duplicate-key",
   "jobs:\n", "concurrency:\n  group: again-${{ #{RULE} }}\n  cancel-in-progress: true\njobs:\n"],
  ["same key twice inside a job", "duplicate-key",
   "    runs-on: macos-15\n", "    runs-on: macos-15\n    runs-on: macos-15\n"],
  ["group keyed on the ref", "concurrency",
   "good-${{ #{RULE} }}", "good-${{ github.ref }}"],
  ["no concurrency block", "concurrency",
   "concurrency:\n  group: good-${{ #{RULE} }}\n  cancel-in-progress: true\n", ""],
  ["cancel-in-progress false", "concurrency",
   "cancel-in-progress: true", "cancel-in-progress: false"],
  ["macOS in the pull_request branch of the matrix", "macos-on-pr",
   %q('["ubuntu-24.04"]' ||), %q('["macos-15", "ubuntu-24.04"]' ||)],
  ["matrix that does not look at the event", "macos-on-pr",
   %q(${{ fromJSON(github.event_name == 'pull_request' && '["ubuntu-24.04"]' || '["macos-15", "ubuntu-24.04"]') }}),
   "[macos-15, ubuntu-24.04]"],
  ["include entry for macOS without the event test", "macos-on-pr",
   %q(github.event_name != 'pull_request' && '{"runner":"macos-15"},' || '',), %q('{"runner":"macos-15"},',)],
  ["plain macOS job without `if`", "macos-on-pr",
   "    if: github.event_name != 'pull_request'\n", ""],
  ["macOS when the test is the wrong way round", "macos-on-pr",
   %q(github.event_name != 'pull_request' && '{"runner":"macos-15"},' || '',),
   %q(github.event_name == 'pull_request' && '{"runner":"macos-15"},' || '',)],
  ["macOS guarded by a test that pull_request passes", "macos-on-pr",
   %q(github.event_name != 'pull_request' && '{"runner":"macos-15"},' || '',),
   %q(github.event_name != 'push' && '{"runner":"macos-15"},' || '',)],
  ["job `if` with an `||` that lets pull_request through", "macos-on-pr",
   "    if: github.event_name != 'pull_request'\n", "    if: github.event_name != 'pull_request' || github.ref_name == 'x'\n"],
  ["empty pull_request branch that falls through to macOS", "macos-on-pr",
   %q('["ubuntu-24.04"]' ||), %q('' ||)],
  ["choice between the lists that is not the event test", "macos-on-pr",
   %q{fromJSON(github.event_name == 'pull_request' && '["ubuntu-24.04"]'}, %q{fromJSON(inputs.small && '["ubuntu-24.04"]'}],
  ["macOS label built outside the quotes", "macos-on-pr",
   "    runs-on: ${{ matrix.os }}\n", "    runs-on: macos-${{ matrix.os }}\n"],
  ["top-level write permission", "permissions",
   "permissions:\n  contents: read\nconcurrency", "permissions:\n  contents: write\nconcurrency"],
  ["top-level write next to contents: read", "permissions",
   "permissions:\n  contents: read\nconcurrency", "permissions:\n  contents: read\n  actions: write\nconcurrency"],
  ["top-level permissions without contents", "permissions",
   "permissions:\n  contents: read\nconcurrency", "permissions:\n  actions: read\nconcurrency"],
  ["top-level write-all", "permissions",
   "permissions:\n  contents: read\nconcurrency", "permissions: write-all\nconcurrency"],
  ["no top-level permissions", "permissions",
   "permissions:\n  contents: read\nconcurrency", "concurrency"],
  ["a job that grants write", "permissions",
   "    permissions:\n      contents: read\n", "    permissions:\n      contents: write\n"],
  ["Cargo.lock in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["Cargo.lock", "crates/good/**", ".github/workflows/good.yml"])],
  ["every crate in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/**", ".github/workflows/good.yml"])],
  ["Cargo.lock behind a wildcard in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["**/Cargo.lock", "crates/good/**", ".github/workflows/good.yml"])],
  ["everything in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["**"])],
  ["pull_request without paths", "pr-paths",
   %Q(  pull_request:\n    paths: ["crates/good/**", ".github/workflows/good.yml"]\n), "  pull_request:\n"]
].freeze

def self_test
  failures = []
  Dir.mktmpdir("workflow-rules") do |dir|
    good = File.join(dir, "good.yml")
    File.write(good, GOOD)
    found = check_file(good)
    failures << "the good workflow is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # The workspace-wide checks may list Cargo.lock; nothing else of theirs is relaxed.
    wide = File.join(dir, "ci-pr-full.yml")
    File.write(wide, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]),
                              %q(paths: ["Cargo.lock", "crates/**"])))
    found = check_file(wide)
    failures << "a workspace-wide check is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # cancel-in-progress as an expression that is true on pull_request is the same rule.
    expr = File.join(dir, "expr.yml")
    File.write(expr, GOOD.sub("cancel-in-progress: true", "cancel-in-progress: ${{ github.event_name == 'pull_request' }}"))
    found = check_file(expr)
    failures << "cancel-in-progress as an expression is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # `*` stays inside one segment: files directly under crates/ are not "every crate".
    flat = File.join(dir, "flat.yml")
    File.write(flat, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/*", "*/Cargo.lock"])))
    found = check_file(flat)
    failures << "a one-segment wildcard is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # The same guard written with another event and with fromJSON around each list.
    other = File.join(dir, "other.yml")
    File.write(other, GOOD.sub(%q{${{ fromJSON(github.event_name == 'pull_request' && '["ubuntu-24.04"]' || '["macos-15", "ubuntu-24.04"]') }}},
                               %q{${{ github.event_name != 'push' && fromJSON('["ubuntu-24.04"]') || fromJSON('["ubuntu-24.04", "macos-15"]') }}})
                          .sub("    if: github.event_name != 'pull_request'\n", "    if: github.event_name == 'push'\n"))
    found = check_file(other)
    failures << "a guard on another event is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    unless File.read(other).include?("!= 'push' && fromJSON") && File.read(other).include?("if: github.event_name == 'push'")
      failures << "the other-event fixture was not built"
    end

    # An extra read scope at the top level is still read-only.
    reads = File.join(dir, "reads.yml")
    File.write(reads, GOOD.sub("permissions:\n  contents: read\nconcurrency", "permissions:\n  contents: read\n  actions: read\nconcurrency"))
    found = check_file(reads)
    failures << "a second read scope is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # deny.yml may list the root deny.toml (its own source), and nothing else of that kind.
    deny = File.join(dir, "deny.yml")
    File.write(deny, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["deny.toml", "crates/**/deny.toml"])))
    found = check_file(deny)
    failures << "deny.yml with deny.toml is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    File.write(deny, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["deny.toml", "Cargo.lock"])))
    rules = check_file(deny).map(&:rule)
    failures << "deny.yml with Cargo.lock: expected one pr-paths finding, got #{rules.inspect}" unless rules == ["pr-paths"]

    # pr-coverage: a set with a workspace-wide check must see every root file on a pull request.
    set = File.join(dir, "set")
    Dir.mkdir(set)
    lane = File.join(set, "ci-pr-fast.yml")
    part = File.join(set, "part.yml")
    lane_paths = %q(paths: ["Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "deny.toml", "crates/**"])
    File.write(lane, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), lane_paths))
    File.write(part, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/good/**", ".cargo/config.toml", ".gitattributes"])))
    found = [lane, part].flat_map { |f| check_file(f) } + uncovered([lane, part])
    failures << "a covering set is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    File.write(part, GOOD)
    missing = uncovered([lane, part]).map(&:message)
    unless missing.size == 2 && missing.all? { |m| m.include?(".cargo/config.toml") || m.include?(".gitattributes") }
      failures << "a set that leaves two root files unseen: expected two pr-coverage findings, got #{missing.inspect}"
    end
    File.write(lane, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["Cargo.toml", "rust-toolchain.toml", "deny.toml", "crates/**"])))
    missing = uncovered([lane, part]).map(&:message)
    failures << "a set without Cargo.lock: expected it among the findings, got #{missing.inspect}" unless missing.any? { |m| m.include?("'Cargo.lock'") }
    failures << "a set without a workspace-wide check is asked for coverage" unless uncovered([part]).empty?

    # A release workflow (no pull_request) may grant write in a job and needs no group.
    release = File.join(dir, "release.yml")
    File.write(release, "on:\n  push:\n    tags: ['v*']\npermissions:\n  contents: read\njobs:\n  publish:\n" \
                        "    runs-on: macos-15\n    permissions:\n      contents: write\n    steps:\n      - run: 'true'\n")
    found = check_file(release)
    failures << "a tag-only workflow is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    FAULTS.each_with_index do |(label, rule, from, to), index|
      unless GOOD.include?(from)
        failures << "#{label}: the text to replace is not in the good workflow"
        next
      end
      path = File.join(dir, "fault-#{index}.yml")
      File.write(path, GOOD.sub(from) { to })
      rules = check_file(path).map(&:rule).uniq
      failures << "#{label}: expected [#{rule}], got #{rules.inspect}" unless rules == [rule]
    end
  end
  if failures.empty?
    puts "self-test: #{FAULTS.size} planted faults found, each under its own rule; 8 good files clean; coverage of the root files checked"
    return true
  end
  failures.each { |f| warn "self-test FAILED: #{f}" }
  false
end

if ARGV == ["--self-test"]
  exit(self_test ? 0 : 1)
elsif ARGV.empty? || ARGV.any? { |a| a.start_with?("-") }
  warn "usage: workflow_rules.rb --self-test | workflow_rules.rb <workflow.yml>..."
  exit 2
end

findings = ARGV.sort.flat_map { |path| check_file(path) } + uncovered(ARGV.sort)
findings.each { |f| puts f }
puts "#{ARGV.size} workflow files, #{findings.size} finding#{'s' unless findings.size == 1}"
exit(findings.empty? ? 0 : 1)
