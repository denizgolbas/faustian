#!/usr/bin/env ruby
# frozen_string_literal: true

# Rules every file in .github/workflows must keep (plan/13, "hızlandırma kuralları"; PRs #149 and
# #174). Standard library only.
#
#   ruby .github/scripts/workflow_rules.rb .github/workflows    the directory (*.yml and *.yaml),
#                                                               and the coverage of every tracked file
#   ruby .github/scripts/workflow_rules.rb <workflow.yml>...    the given files only
#   ruby .github/scripts/workflow_rules.rb --self-test          planted faults must be found
#
# duplicate-key   no mapping has the same key twice (GitHub rejects the file; a merge of two
#                 branches that each add a block is how it happens)
# concurrency     a workflow that starts on pull_request or on push to a branch has a concurrency
#                 block whose group is "<name>-${{ (github.event_name == 'workflow_dispatch' ||
#                 github.event_name == 'schedule') && github.run_id || github.ref }}" with
#                 cancel-in-progress `${{ github.event_name == 'pull_request' }}` (CANCEL). One
#                 group per pull request and one for v3. A newer push to a pull request replaces
#                 its run that is still going; a run on v3 goes to its end, and a newer push
#                 replaces only the one waiting behind it (with merges every few minutes a v3 run
#                 that a push cancelled never finished). So a workflow on push to a branch has
#                 CANCEL (or `false` without pull_request), one only on pull_request CANCEL or
#                 `true`. Manual and scheduled runs are alone in their group and never cancelled
# macos-on-pr     no job can get a macOS runner on pull_request: a macOS label is only allowed in
#                 the branch of an expression that pull_request does not take (the event test
#                 may name pull_request or another event), or in a job whose `if:` is false on
#                 pull_request
# windows-on-pr   the same for a Windows runner: on a pull request only Linux jobs run; macOS and
#                 Windows run on v3 when v3-heavy starts them, or by hand on a branch
# macos-listed    only the workflows on the MACOS list below may have a macOS job: GitHub is
#                 short of macOS arm64 machines (nearly a third of the jobs got none), so macOS is kept
#                 for what macOS alone can show (window, web view, accessibility, sockets and
#                 process life); Linux tests the rest
# permissions     top-level permissions give `contents: read` and nothing but read; a workflow
#                 with a pull_request trigger grants no write permission in any job. The one
#                 exception is a closed-only workflow (below): a job of it may grant
#                 `actions: write`, and nothing else, if none of its steps `uses:` an action
# pr-target       no workflow uses pull_request_target (it runs on every pull request with the
#                 base repository's token)
# pr-paths        a pull_request trigger has `paths`. Outside the workspace-wide checks no pattern
#                 matches Cargo.lock, the root Cargo.toml, rust-toolchain.toml or deny.toml, no
#                 pattern matches two different crates, and a path under crates/ names its crate:
#                 a pull request starts only the workflows of the parts it touches. A closed-only
#                 workflow (`pull_request: types: [closed]`) has no paths: it tidies up after
#                 every pull request, whatever it touched
# rust-cache-save every Swatinem/rust-cache step says `save-if:`, and it is `false` or an expression
#                 that is true on v3 only (it names refs/heads/v3); the rust-setup action is given no
#                 `save:` but such a one. The repository's Actions cache holds 10 GB: caches saved
#                 on pull requests and branches, read by no one else, and on v3 by every workflow,
#                 pushed out within 20 minutes the one every pull request reads (#1170's measurement).
#                 Which ones save on v3 is said in .github/actions/rust-setup (save)
# pipefail        a `run` step with a pipe runs with pipefail: its shell is `bash` (GitHub then runs
#                 `bash -eo pipefail`) or its script says `set -o pipefail`. With no `shell:` a Linux
#                 or macOS step runs `bash -e`, where the pipe's last command decides: the fuzz step
#                 of s4-kod-select piped through tail and tee, and a crash left the job green. A
#                 job's `defaults: run:` replaces the workflow's whole (a job that sets only its
#                 working-directory has no shell). PowerShell and Windows' default shell are left out
# pr-coverage     for the directory: every tracked file starts at least one pull_request workflow
#                 or is on the EXEMPT list below (and every entry of that list is still needed);
#                 each root configuration file starts both CI lanes

require "psych"
require "tmpdir"

RULE = "(github.event_name == 'workflow_dispatch' || github.event_name == 'schedule') && github.run_id || github.ref"
# The form before it: only pull requests shared a group, every push to v3 ran to its end.
OLD_RULE = "github.event_name == 'pull_request' && github.ref || github.run_id"
# The workspace-wide checks: the only workflows that may see every Cargo.lock change on a pull
# request: the two CI lanes, and the start-time smoke that compares the PR's head with its base
# (plan/09, T-1.8) and so has to see every crate.
WORKSPACE_WIDE = %w[ci-pr-fast ci-pr-full perf-t1-smoke].freeze
# Cancels a pull request's older run, never a run on v3 (the concurrency rule).
CANCEL = "${{ github.event_name == 'pull_request' }}"
# The workflows that may have a macOS job (macos-listed), and why macOS shows something there
# that Linux does not. Chosen by hand: a scan for macOS-only code misses behaviour that differs,
# such as a closed socket's peer credentials (#459).
MACOS = {
  "faustian-app" => "the app's window and its WKWebView",
  "s3-chats" => "chat pages in WKWebView: drawing, memory",
  "t01-driver" => "the driver against WKWebView",
  "s1-focus" => "keyboard focus between the native window and the web view",
  "s1-hello" => "the first window, Metal shaders, hidden mode",
  "s1-freeze" => "a popup over WKWebView as a GPUI native view, the window's own pixels",
  "s2-a11y" => "NSAccessibility",
  "t02-headless" => "headless drawing with Metal",
  "faustian-hub-client" => "starting and reaching the hub: process life, sockets",
  "faustian-hub-wire" => "the hub's socket and its peer credentials",
  "faustian-listen" => "the Swift speech helper; it needs the macOS 26 SDK",
  "ci-pr-full" => "the whole workspace, only when started by hand with `mac`",
  "ci-nightly" => "scheduled; schedules fire only on main",
  "bench-smoke" => "benchmarks per system, by hand",
  "v2-baseline" => "v2's baseline: the macOS release app driven over CDP, by hand",
  "type-present" => "ED-S4-13: a GPUI window's key → presented time from Metal, by hand",
  "s4-measure" => "ED-S4-14: the S4 report's numbers on macos-15 arm64, which stands in for R-mac (plan/13, 29 Dec), by hand",
  "perf-t2" => "timings per system, by hand",
  "s8-mac" => "signing and notarising for macOS",
  "s8-mac-pool" => "s8-mac's runner pool",
  "s8-queue-probe" => "measures the runner queues",
  "wbs1te-spike" => "crash capture: Mach exception ports and the out-of-process minidump, by hand",
  "design-shots" => "design/shots are taken on macOS with the system font; compared with today's drawing there"
}.freeze
# A catch-all file that is one workflow's own source: deny.yml compares every stand-alone
# workspace's deny.toml with the root one.
OWN_FILE = { "deny" => %w[deny.toml] }.freeze
# Files that almost every Rust pull request touches or that belong to the whole workspace. A
# pull_request path pattern that matches one of them is a catch-all; so is one pattern that
# matches files of two different crates.
CATCH_ALL = %w[Cargo.lock Cargo.toml rust-toolchain.toml deny.toml].freeze
ANY_CRATE = [
  %w[crates/workflow-rules-probe-a/src/lib.rs crates/workflow-rules-probe-b/tests/it.rs],
  %w[crates/workflow-rules-probe-a/src/lib.rs crates/workflow-rules-probe-b/src/lib.rs],
  %w[crates/workflow-rules-probe-a/Cargo.toml crates/workflow-rules-probe-b/Cargo.toml]
].freeze
# Patterns over every crate that are one workflow's own subject: deny.yml guards the manifests,
# lock files and deny.toml of every stand-alone workspace under crates/.
OWN_PATTERN = { "deny" => %w[crates/**/Cargo.toml crates/**/Cargo.lock crates/**/deny.toml] }.freeze
# The two CI lanes. Root configuration acts on everything, so a pull request that changes one of
# these files starts both (workflows of crates that read a file may list it as well).
LANES = %w[ci-pr-fast ci-pr-full].freeze
ROOT_CONFIG = %w[Cargo.lock Cargo.toml rust-toolchain.toml deny.toml .gitattributes .cargo/config.toml
                 clippy.toml rustfmt.toml].freeze
# This workflow runs on every pull request, to see a new path that nothing else would see. When
# coverage is counted it stands only for what it checks: the workflow files, this script, and the
# list of workflows v3-heavy starts (v3_heavy.rb --check).
GATE = %w[workflow-rules].freeze
GATE_SEES = %w[.github/workflows/** .github/scripts/workflow_rules.rb .github/scripts/v3_heavy.rb .github/v3-heavy.yml].freeze
# Tracked paths that need not start any pull_request workflow. Everything else must. Documents and
# evidence by kind; code with no pull_request workflow by name, with the reason.
EVIDENCE = %w[txt json jsonl log png jpg tsv csv].freeze
EXEMPT = {
  "plan/**" => "plan documents",
  ".faustian/project/**" => "item files",
  "**/*.md" => "documents",
  ".gitignore" => "no workflow reads it",
  "bench/**" => "v2 bench scripts, run by hand (bench-smoke is dispatch only)",
  "helpers/faustian-listen/**" => "macOS-only helper: faustian-listen runs on push to v3, not on pull requests",
  "spikes/wsy7bt/logs/**" => "run logs of a spike, with their marker files",
  "spikes/kzejng/mutations.py" => "the script behind a spike report's mutation table",
  "spikes/sf8c2j/olcum/**" => "measurement page of a spike report",
  "spikes/2f13h8/**" => "spike code with no CI of its own",
  "spikes/cdm56e/**" => "spike code; s6-faustian-term runs on its item branch only",
  "spikes/nbhdjh/**" => "spike code; only spikes/nbhdjh/sea is built in CI (oracle, nf7db4-cli)",
  "spikes/q2xhk8/**" => "spike code with no CI of its own",
  "spikes/s7/**" => "spike code with no CI of its own",
  "spikes/s10/**" => "spike code with no CI of its own (macOS only, run by hand)",
  "spikes/y92dkr/**" => "spike code; the s8-* release workflows run on tags only"
}.merge(EVIDENCE.to_h { |ext| ["spikes/**/*.#{ext}", "spike evidence (#{ext})"] }).freeze
IS_PR = "github.event_name == 'pull_request'"
# What a job of a closed-only workflow may write: the runs of the closed pull request's branch.
CLOSED_WRITES = %w[actions].freeze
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
  CATCH_ALL.find { |file| matcher.match?(file) } ||
    (ANY_CRATE.any? { |pair| pair.all? { |file| matcher.match?(file) } } ? "every crate" : nil)
end

def strings(value, out = [])
  case value
  when String then out << value
  when Array then value.each { |v| strings(v, out) }
  when Hash then value.each_value { |v| strings(v, out) }
  end
  out
end

# True when no `label` (macOS by default) in `text` can reach a pull_request run.
def macos_guarded?(text, label = /macos/i)
  return true unless text =~ label
  return false unless text.include?("${{")

  literals = []
  text.scan(/'((?:[^']|'')*)'/) { literals << [Regexp.last_match(1), Regexp.last_match.begin(0)] }
  # A label outside every quoted literal of the expression is not guarded.
  return false if text.gsub(/'(?:[^']|'')*'/, "") =~ label

  literals.all? do |literal, start|
    next true unless literal =~ label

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

# A rust-cache `save-if` (or rust-setup `save`) that saves on v3 only: false, or an expression
# that names refs/heads/v3 and no `||` that could make it true elsewhere.
def v3_only_save?(value)
  text = value.to_s.strip
  return true if %w[false 'false'].include?(text) || value == false

  text.include?("github.ref == 'refs/heads/v3'") && !text.include?("||")
end

# The MACOS list check_file holds a workflow to; the self-test turns it off (nil) for its fixtures.
$macos_listed = MACOS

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
  # Only the closing of a pull request starts it: no paths, and the runs of its branch may be
  # cancelled with `actions: write` by steps that run no action (so no code of the branch).
  closed_only = pr && on["pull_request"].is_a?(Hash) && on["pull_request"]["types"] == ["closed"]
  push = on.key?("push")
  if on.key?("pull_request_target")
    add.call("pr-target", "pull_request_target is not allowed: it runs on every pull request with the base repository's token")
  end

  # concurrency
  conc = doc["concurrency"]
  group = conc.is_a?(Hash) ? conc["group"].to_s : conc.to_s
  cancel = conc.is_a?(Hash) ? conc["cancel-in-progress"] : nil
  push_trigger = on["push"]
  branch_push = push && !(push_trigger.is_a?(Hash) && push_trigger.key?("tags") && !push_trigger.key?("branches"))
  if pr || branch_push
    what = pr ? "pull_request" : "push to a branch"
    if conc.nil?
      add.call("concurrency", "#{what} trigger without a concurrency block")
    elsif group.include?(OLD_RULE)
      add.call("concurrency", "group '#{group}' is the old form (pushes to v3 never cancelled); use '<name>-${{ #{RULE} }}'")
    elsif !group.include?(RULE)
      add.call("concurrency", "group '#{group}' is not '<name>-${{ #{RULE} }}'")
    elsif branch_push && !(cancel.to_s == CANCEL || (!pr && cancel == false))
      add.call("concurrency", "cancel-in-progress #{cancel.inspect} on push to a branch: use '#{CANCEL}' " \
                              "(a run on v3 cancelled by the next push never finishes)")
    elsif !branch_push && !(cancel.to_s == CANCEL || cancel == true)
      add.call("concurrency", "cancel-in-progress #{cancel.inspect}: a pull request's older run is not cancelled")
    end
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
      if closed_only
        steps = job.is_a?(Hash) && job["steps"].is_a?(Array) ? job["steps"] : []
        actionless = steps.none? { |step| step.is_a?(Hash) && step.key?("uses") } && !job["uses"]
        writes -= CLOSED_WRITES if actionless
      end
      add.call("permissions", "job '#{id}' grants #{writes.join(', ')}: write in a pull_request workflow") unless writes.empty?
    end
  end

  # macos-listed
  unless $macos_listed.nil? || $macos_listed.key?(name)
    jobs.each do |id, job|
      next unless job.is_a?(Hash)

      texts = strings(job["runs-on"]) + strings(job["strategy"])
      texts += strings(job["with"]) if job["uses"]
      next unless texts.any? { |t| t =~ /macos/i }

      add.call("macos-listed", "job '#{id}' has a macOS runner, but #{name} is not on the MACOS list " \
                               "(GitHub is short of macOS machines; Linux tests what is not macOS-only)")
    end
  end

  # rust-cache-save
  jobs.each do |id, job|
    steps = job.is_a?(Hash) && job["steps"].is_a?(Array) ? job["steps"] : []
    steps.each do |step|
      next unless step.is_a?(Hash)

      uses = step["uses"].to_s
      with = step["with"].is_a?(Hash) ? step["with"] : {}
      if uses.start_with?("Swatinem/rust-cache@")
        if !with.key?("save-if")
          add.call("rust-cache-save", "job '#{id}': rust-cache without `save-if:` saves on every branch and pull request; " \
                                      "say `save-if: false` (or true on v3 only, see .github/actions/rust-setup)")
        elsif !v3_only_save?(with["save-if"])
          add.call("rust-cache-save", "job '#{id}': rust-cache `save-if: #{with['save-if']}` is not false nor true on v3 only")
        end
      elsif uses.end_with?("/actions/rust-setup") && with.key?("save") && !v3_only_save?(with["save"])
        add.call("rust-cache-save", "job '#{id}': rust-setup `save: #{with['save']}` is not false nor true on v3 only")
      end
    end
  end

  # pipefail
  top_shell = doc.dig("defaults", "run", "shell") if doc["defaults"].is_a?(Hash) && doc["defaults"]["run"].is_a?(Hash)
  jobs.each do |id, job|
    next unless job.is_a?(Hash) && job["steps"].is_a?(Array)

    job_run = job["defaults"]["run"] if job["defaults"].is_a?(Hash)
    job_shell = job_run.is_a?(Hash) ? job_run["shell"] : top_shell
    runners = strings(job["runs-on"]) + strings(job["strategy"])
    windows_only = runners.any? { |t| t =~ /windows/i } && runners.none? { |t| t =~ /ubuntu|macos/i }
    job["steps"].each_with_index do |step, index|
      next unless step.is_a?(Hash) && step["run"].is_a?(String)

      shell = (step["shell"] || job_shell)&.to_s&.strip
      next if shell.nil? ? windows_only : shell =~ /pwsh|powershell|cmd/i
      next if shell == "bash"

      script = step["run"].lines.reject { |l| l.strip.start_with?("#") }.join
      next unless script =~ /(?<![|])\|(?![|&])/
      next if script =~ /\bset\s+-\w*o\s+pipefail\b/

      label = step["name"] || "step #{index + 1}"
      add.call("pipefail", "job '#{id}', #{label}: a pipe on #{shell ? "`shell: #{shell}`" : 'the default shell (bash -e)'} " \
                           "without pipefail; say `shell: bash` or `set -o pipefail`")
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
    texts.reject { |t| macos_guarded?(t, /windows/i) }.uniq.each do |t|
      add.call("windows-on-pr", "job '#{id}' can get a Windows runner on pull_request: #{t.strip[0, 120]}")
    end
  end

  # pr-paths
  pr_trigger = on["pull_request"]
  paths = pr_trigger.is_a?(Hash) ? pr_trigger["paths"] : nil
  if !paths.is_a?(Array) || paths.empty?
    add.call("pr-paths", "pull_request trigger without paths") unless GATE.include?(name) || closed_only
  elsif !WORKSPACE_WIDE.include?(name)
    paths.map(&:to_s).each do |entry|
      next if OWN_PATTERN.fetch(name, []).include?(entry)

      if (what = catch_all(entry))
        next if OWN_FILE.fetch(name, []).include?(what)

        add.call("pr-paths", "pull_request path '#{entry}' matches #{what}; only the workspace-wide " \
                             "checks (#{WORKSPACE_WIDE.join(', ')}) may")
      elsif entry.start_with?("crates/") && entry.split("/")[1].to_s !~ /\A[A-Za-z0-9_.-]+\z/
        add.call("pr-paths", "pull_request path '#{entry}' names no crate: write crates/<name>/...")
      end
    end
  end
  findings
end

# The pull_request path patterns of each workflow file, as [name, [regexp, ...]].
def pr_patterns(paths)
  paths.map do |path|
    doc = Psych.parse_file(path).to_ruby
    trigger = doc.is_a?(Hash) ? triggers(doc)["pull_request"] : nil
    list = trigger.is_a?(Hash) ? trigger["paths"] : nil
    [File.basename(path, ".*"), list.is_a?(Array) ? list.map(&:to_s).reject { |e| e.start_with?("!") }.map { |e| glob(e) } : []]
  rescue Psych::SyntaxError
    [File.basename(path, ".*"), []]
  end
end

# pr-coverage for a whole directory: `paths` are its workflow files, `tracked` the tracked files.
def coverage(dir, paths, tracked, exempt = EXEMPT)
  add = []
  report = ->(message) { add << Finding.new(dir, "pr-coverage", message) }
  patterns = pr_patterns(paths).map { |name, list| GATE.include?(name) ? [name, GATE_SEES.map { |e| glob(e) }] : [name, list] }
  seen = ->(file) { patterns.any? { |_, list| list.any? { |m| m.match?(file) } } }
  exemptions = exempt.keys.to_h { |pattern| [pattern, glob(pattern)] }

  unseen = tracked.reject { |file| seen.call(file) }
  loose = unseen.reject { |file| exemptions.any? { |_, m| m.match?(file) } }
  loose.first(20).each { |file| report.call("'#{file}' starts no pull_request workflow and is not on the EXEMPT list") }
  report.call("... and #{loose.size - 20} more such files") if loose.size > 20
  exemptions.each do |pattern, matcher|
    next if unseen.any? { |file| matcher.match?(file) }

    report.call("EXEMPT entry '#{pattern}' is not needed any more: every file it matches starts a workflow, or none exists")
  end

  (ROOT_CONFIG & tracked).each do |file|
    LANES.each do |lane|
      list = patterns.find { |name, _| name == lane }&.last
      report.call("'#{file}' does not start #{lane}: root configuration starts both CI lanes") unless list&.any? { |m| m.match?(file) }
    end
  end
  [add, unseen.size, loose.size]
end

# Both extensions GitHub loads from the directory.
def workflow_files(dir)
  (Dir[File.join(dir, "*.yml")] + Dir[File.join(dir, "*.yaml")]).sort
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
    group: good-${{ (github.event_name == 'workflow_dispatch' || github.event_name == 'schedule') && github.run_id || github.ref }}
    cancel-in-progress: ${{ github.event_name == 'pull_request' }}
  defaults:
    run:
      shell: bash
  jobs:
    test:
      runs-on: ${{ matrix.os }}
      strategy:
        matrix:
          os: ${{ fromJSON(github.event_name == 'pull_request' && '["ubuntu-24.04"]' || '["macos-15", "ubuntu-24.04"]') }}
      steps:
        - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
          with:
            key: good
            save-if: ${{ github.ref == 'refs/heads/v3' }}
        - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
          with:
            save-if: false
        - uses: ./.github/actions/rust-setup
          with:
            save: "false"
        - run: "true"
        - run: cargo test 2>&1 | tee test.txt
        - name: own shell
          run: cargo test 2>&1 | tail -5
          shell: bash
        - name: says pipefail
          run: |
            set -euo pipefail
            cargo test 2>&1 | tail -5
          shell: sh
        - run: Get-ChildItem | Select-Object -First 1
          shell: pwsh
        - run: echo "${{ github.ref == 'refs/heads/v3' || github.ref == 'refs/heads/main' }}"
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
    windows:
      if: github.event_name != 'pull_request'
      runs-on: windows-2025
      defaults:
        run:
          working-directory: crates/good
      steps:
        - run: Get-ChildItem | Select-Object -First 1
YAML

# [label, expected rule, text to replace in GOOD, replacement]
FAULTS = [
  ["second concurrency block", "duplicate-key",
   "jobs:\n", "concurrency:\n  group: again-${{ #{RULE} }}\n  cancel-in-progress: #{CANCEL}\njobs:\n"],
  ["same key twice inside a job", "duplicate-key",
   "    runs-on: macos-15\n", "    runs-on: macos-15\n    runs-on: macos-15\n"],
  ["group keyed on the ref", "concurrency",
   "good-${{ #{RULE} }}", "good-${{ github.ref }}"],
  ["no concurrency block", "concurrency",
   "concurrency:\n  group: good-${{ #{RULE} }}\n  cancel-in-progress: #{CANCEL}\n", ""],
  ["the old pull-request-only group", "concurrency",
   "good-${{ #{RULE} }}", "good-${{ #{OLD_RULE} }}"],
  ["a group that never cancels a push (run id for everything but pull requests)", "concurrency",
   "good-${{ #{RULE} }}", "good-${{ github.event_name != 'pull_request' && github.run_id || github.ref }}"],
  ["a push to v3 that cancels the run going on", "concurrency",
   "cancel-in-progress: #{CANCEL}", "cancel-in-progress: true"],
  ["cancel-in-progress false with a pull_request trigger", "concurrency",
   "cancel-in-progress: #{CANCEL}", "cancel-in-progress: false"],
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
  ["Windows in the pull_request branch of the matrix", "windows-on-pr",
   %q('["ubuntu-24.04"]' ||), %q('["windows-2025", "ubuntu-24.04"]' ||)],
  ["a plain Windows job on pull_request", "windows-on-pr",
   "    if: github.event_name != 'pull_request'\n    runs-on: macos-15\n", "    runs-on: windows-2025\n"],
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
  ["one sub-path of every crate in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/*/src/**", ".github/workflows/good.yml"])],
  ["the sources of every crate, written without `crates/`", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["**/src/**", ".github/workflows/good.yml"])],
  ["the manifest of every crate, written without `crates/`", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["*/*/Cargo.toml", ".github/workflows/good.yml"])],
  ["a crate chosen by wildcard in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/goo*/**", ".github/workflows/good.yml"])],
  ["every manifest under crates/ in the pull_request paths", "pr-paths",
   %q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/**/Cargo.toml", ".github/workflows/good.yml"])],
  ["pull_request_target next to pull_request", "pr-target",
   "  workflow_dispatch:\n", "  workflow_dispatch:\n  pull_request_target:\n    paths: [\"crates/good/**\"]\n"],
  ["rust-cache without save-if", "rust-cache-save",
   "          key: good\n          save-if: ${{ github.ref == 'refs/heads/v3' }}\n", "          key: good\n"],
  ["rust-cache that saves on every branch", "rust-cache-save",
   "save-if: ${{ github.ref == 'refs/heads/v3' }}", "save-if: true"],
  ["rust-cache that saves on v3 or anywhere else", "rust-cache-save",
   "save-if: ${{ github.ref == 'refs/heads/v3' }}", "save-if: ${{ github.ref == 'refs/heads/v3' || github.event_name == 'pull_request' }}"],
  ["rust-setup told to save everywhere", "rust-cache-save",
   %q(save: "false"), %q(save: "true")],
  ["a pipe on the default shell", "pipefail",
   "defaults:\n  run:\n    shell: bash\njobs:\n", "jobs:\n"],
  ["a job's defaults hide the workflow's shell", "pipefail",
   "    runs-on: ${{ matrix.os }}\n", "    runs-on: ${{ matrix.os }}\n    defaults:\n      run:\n        working-directory: crates/good\n"],
  ["a pipe on sh without pipefail", "pipefail",
   "          set -euo pipefail\n", "          set -eu\n"],
  ["pull_request without paths", "pr-paths",
   %Q(  pull_request:\n    paths: ["crates/good/**", ".github/workflows/good.yml"]\n), "  pull_request:\n"]
].freeze

def self_test
  failures = []
  $macos_listed = nil
  Dir.mktmpdir("workflow-rules") do |dir|
    # macos-listed: the good workflow (three macOS jobs) is fine on the list and not off it; a
    # listed name's Linux-only workflow is fine anyway.
    $macos_listed = { "listed" => "a test" }
    listed = File.join(dir, "listed.yml")
    File.write(listed, GOOD)
    found = check_file(listed)
    failures << "a listed workflow with macOS is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    unlisted = File.join(dir, "unlisted.yml")
    File.write(unlisted, GOOD)
    got = check_file(unlisted).map { |f| [f.rule, f.message[/job '[^']+'/]] }
    want = [["macos-listed", "job 'test'"], ["macos-listed", "job 'include-form'"], ["macos-listed", "job 'push-only'"]]
    failures << "an unlisted workflow with macOS: expected #{want.inspect}, got #{got.inspect}" unless got == want
    linux = GOOD.gsub('"macos-15", ', "").gsub(%q('{"runner":"macos-15"},'), "''").sub("runs-on: macos-15", "runs-on: ubuntu-24.04")
    File.write(unlisted, linux)
    found = check_file(unlisted)
    failures << "an unlisted Linux-only workflow is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    failures << "the Linux-only fixture still has macOS" if linux =~ /macos/i
    $macos_listed = nil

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

    # A workflow that starts only on push to a branch needs the block too; one on tags does not.
    pushed = File.join(dir, "pushed.yml")
    push_only = GOOD.sub(%Q(  pull_request:\n    paths: ["crates/good/**", ".github/workflows/good.yml"]\n), "")
    File.write(pushed, push_only)
    found = check_file(pushed)
    failures << "a push-only workflow with the block is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    File.write(pushed, push_only.sub("concurrency:\n  group: good-${{ #{RULE} }}\n  cancel-in-progress: #{CANCEL}\n", ""))
    rules = check_file(pushed).map(&:rule)
    failures << "a push-only workflow without the block: expected [concurrency], got #{rules.inspect}" unless rules == ["concurrency"]
    failures << "the push-only fixture was not built" if push_only == GOOD || File.read(pushed).include?("concurrency:")

    # `*` stays inside one segment: `*.rs` is the root's own files, not every crate's.
    flat = File.join(dir, "flat.yml")
    File.write(flat, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["*.rs", "*/Cargo.lock"])))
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

    # pull_request_target alone (no pull_request trigger) is refused too.
    target = File.join(dir, "target.yml")
    File.write(target, "on:\n  pull_request_target:\npermissions:\n  contents: read\njobs:\n  a:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: 'true'\n")
    rules = check_file(target).map(&:rule)
    failures << "pull_request_target alone: expected [pr-target], got #{rules.inspect}" unless rules == ["pr-target"]

    # deny.yml may list its three patterns over every stand-alone workspace; no other workflow may.
    File.write(deny, GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), %q(paths: ["crates/**/Cargo.toml", "crates/**/Cargo.lock", "crates/**/deny.toml", "deny.toml"])))
    found = check_file(deny)
    failures << "deny.yml with its own patterns is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # The gate itself runs on every pull request and has no paths; nothing else may.
    gate = File.join(dir, "workflow-rules.yml")
    File.write(gate, GOOD.sub(%Q(  pull_request:\n    paths: ["crates/good/**", ".github/workflows/good.yml"]\n), "  pull_request:\n"))
    found = check_file(gate)
    failures << "the gate without paths is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?

    # A closed-only workflow has no paths and may cancel runs with actions: write; nothing more.
    closed = File.join(dir, "closed.yml")
    closed_yaml = <<~CLOSED
      on:
        pull_request:
          types: [closed]
      permissions:
        contents: read
      concurrency:
        group: closed-${{ #{RULE} }}
        cancel-in-progress: true
      jobs:
        cancel:
          runs-on: ubuntu-24.04
          permissions:
            actions: write
          steps:
            - run: 'true'
    CLOSED
    File.write(closed, closed_yaml)
    found = check_file(closed)
    failures << "a closed-only workflow is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    [["contents: write next to actions: write", "      actions: write\n", "      actions: write\n      contents: write\n", %w[permissions]],
     ["actions: write with a step that uses an action", "      - run: 'true'\n", "      - uses: actions/checkout@v4\n", %w[permissions]],
     ["actions: write on opened as well", "types: [closed]", "types: [opened, closed]", %w[permissions pr-paths]],
     ["actions: write with no types", "    types: [closed]\n", "", %w[permissions pr-paths]]].each do |label, from, to, want|
      File.write(closed, closed_yaml.sub(from, to))
      rules = check_file(closed).map(&:rule).uniq.sort
      failures << "closed-only, #{label}: expected #{want.inspect}, got #{rules.inspect}" unless rules == want && closed_yaml.include?(from)
    end

    # Push only: `false` will do too; `true` will not. Pull request only: `true` will do.
    File.write(pushed, push_only.sub("cancel-in-progress: #{CANCEL}", "cancel-in-progress: false"))
    found = check_file(pushed)
    failures << "a push-only workflow that never cancels is reported: #{found.map(&:to_s).join('; ')}" unless found.empty?
    File.write(pushed, push_only.sub("cancel-in-progress: #{CANCEL}", "cancel-in-progress: true"))
    rules = check_file(pushed).map(&:rule)
    failures << "a push-only workflow that cancels: expected [concurrency], got #{rules.inspect}" unless rules == ["concurrency"]
    pr_only = File.join(dir, "pr-only.yml")
    File.write(pr_only, GOOD.sub(%Q(  push:\n    branches: [v3]\n    paths: ["Cargo.lock", "crates/good/**", ".github/workflows/good.yml"]\n), "")
                            .sub("cancel-in-progress: #{CANCEL}", "cancel-in-progress: true"))
    found = check_file(pr_only)
    failures << "a pull-request-only workflow that cancels is reported: #{found.map(&:to_s).join('; ')}" unless found.empty? && !File.read(pr_only).include?("push:")

    # A directory is read with both extensions: a faulty .yaml file is found.
    both = File.join(dir, "both")
    Dir.mkdir(both)
    File.write(File.join(both, "good.yml"), GOOD)
    File.write(File.join(both, "other.yaml"), GOOD.sub("cancel-in-progress: #{CANCEL}", "cancel-in-progress: false"))
    listed = workflow_files(both).map { |f| File.basename(f) }
    failures << "a directory is not read with both extensions: #{listed.inspect}" unless listed == %w[good.yml other.yaml]
    rules = workflow_files(both).flat_map { |f| check_file(f) }.map { |f| [File.basename(f.file), f.rule] }
    failures << "the faulty .yaml file: expected one concurrency finding in other.yaml, got #{rules.inspect}" unless rules == [["other.yaml", "concurrency"]]

    # pr-coverage on a small tree: two lanes, one crate workflow, the gate.
    set = File.join(dir, "set")
    Dir.mkdir(set)
    lane_paths = %q(paths: ["Cargo.lock", "Cargo.toml", ".gitattributes", ".cargo/**", "crates/**"])
    write = lambda do |name, paths|
      File.write(File.join(set, name), GOOD.sub(%q(paths: ["crates/good/**", ".github/workflows/good.yml"]), paths))
    end
    write.call("ci-pr-fast.yml", lane_paths)
    write.call("ci-pr-full.yml", lane_paths)
    write.call("part.yml", %q(paths: ["tools/**", ".gitattributes"]))
    File.write(File.join(set, "workflow-rules.yml"), GOOD.sub(%Q(  pull_request:\n    paths: ["crates/good/**", ".github/workflows/good.yml"]\n), "  pull_request:\n"))
    tracked = %w[Cargo.lock Cargo.toml .gitattributes .cargo/config.toml crates/good/src/lib.rs tools/run.sh
                 plan/01.md notes/a.md spikes/x/logs/run.txt]
    exempt = { "plan/**" => "plan", "**/*.md" => "documents", "spikes/**/*.txt" => "evidence" }
    cover = ->(files = tracked, ex = exempt) { coverage(set, workflow_files(set), files, ex).first.map(&:message) }
    found = workflow_files(set).flat_map { |f| check_file(f) }.map(&:to_s) + cover.call
    failures << "a covering tree is reported: #{found.join('; ')}" unless found.empty?

    got = cover.call(tracked + %w[newdir/main.rs])
    failures << "a new path nothing sees: expected one finding naming it, got #{got.inspect}" unless got.size == 1 && got[0].include?("'newdir/main.rs' starts no")
    got = cover.call(tracked, exempt.merge("docs/**" => "documents"))
    failures << "an exemption nothing needs: expected one finding naming it, got #{got.inspect}" unless got.size == 1 && got[0].include?("EXEMPT entry 'docs/**'")
    got = cover.call(tracked, exempt.merge("tools/**" => "tools"))
    failures << "an exemption for files a workflow already sees: expected one finding naming it, got #{got.inspect}" unless got.size == 1 && got[0].include?("EXEMPT entry 'tools/**'")
    got = cover.call(tracked + %w[rust-toolchain.toml])
    unless got.size == 3 && got.count { |m| m.include?("'rust-toolchain.toml' does not start") } == 2
      failures << "a root file no lane lists: expected it unseen and missing from both lanes, got #{got.inspect}"
    end
    write.call("ci-pr-full.yml", %q(paths: ["Cargo.lock", "Cargo.toml", ".cargo/**", "crates/**"]))
    got = cover.call
    failures << "a root file one lane does not list: expected one finding for ci-pr-full, got #{got.inspect}" unless got == ["'.gitattributes' does not start ci-pr-full: root configuration starts both CI lanes"]
    write.call("ci-pr-full.yml", lane_paths)
    File.write(File.join(set, "workflow-rules.yml"), GOOD.sub(%Q(  pull_request:\n    paths: ["crates/good/**", ".github/workflows/good.yml"]\n), %Q(  pull_request:\n    paths: ["**"]\n)))
    got = cover.call(tracked + %w[newdir/main.rs])
    failures << "the gate must not count as coverage: got #{got.inspect}" unless got.size == 1 && got[0].include?("'newdir/main.rs' starts no")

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
  $macos_listed = MACOS
  if failures.empty?
    puts "self-test: #{FAULTS.size} planted faults found, each under its own rule; 13 good files clean, 3 off-list macOS jobs found, 4 closed-only faults found; both extensions read; coverage on a small tree checked"
    return true
  end
  failures.each { |f| warn "self-test FAILED: #{f}" }
  false
end

if ARGV == ["--self-test"]
  exit(self_test ? 0 : 1)
elsif ARGV.empty? || ARGV.any? { |a| a.start_with?("-") }
  warn "usage: workflow_rules.rb --self-test | workflow_rules.rb <directory> | workflow_rules.rb <workflow.yml>..."
  exit 2
end

if ARGV.size == 1 && File.directory?(ARGV[0])
  files = workflow_files(ARGV[0])
  findings = files.flat_map { |path| check_file(path) }
  tracked = IO.popen(%w[git ls-files -z], &:read).split("\0")
  abort "git ls-files gave nothing: run this from the repository" if tracked.empty?
  more, unseen, loose = coverage(ARGV[0], files, tracked)
  findings += more
  findings.each { |f| puts f }
  puts "#{files.size} workflow files, #{tracked.size} tracked files: #{unseen} start no pull_request workflow " \
       "(#{unseen - loose} on the EXEMPT list, #{loose} not), #{findings.size} finding#{'s' unless findings.size == 1}"
else
  findings = ARGV.sort.flat_map { |path| check_file(path) }
  findings.each { |f| puts f }
  puts "#{ARGV.size} workflow files, #{findings.size} finding#{'s' unless findings.size == 1}"
end
exit(findings.empty? ? 0 : 1)
