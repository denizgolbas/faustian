// The job operations of Faustian Link (see link/ops.js and "Faustian Link: the job operations" in
// docs/plans/jobs.md). Grants: `jobs` lists, reads, runs, cancels, pauses and resumes; `jobsAdmin`
// creates, changes and deletes. Agents have `jobs` but never create, change or delete a job (a job
// is persistence: an agent talked into writing one would act again every morning); they run or
// cancel only while faustian.jobs.agentsMayRun is on (`mayRunJobs`), and never from inside a job.
// Outside MCP clients get neither grant unless the user gives it.

const job = { type: 'string', required: true, description: 'The job: its id, its name, or a unique start of either.' };
const run = { type: 'string', required: true, description: 'The run\'s id.' };

function linkRows() {
  return [
    {
      name: 'jobs.list',
      tool: 'list_jobs',
      grant: 'jobs',
      description: 'The jobs: each with its schedule, next run, last outcome, and whether it is paused or needs you.',
      args: {
        state: { type: 'string', description: 'Only jobs that are enabled, paused or needsYou.' },
        folder: { type: 'string', description: 'Only jobs working in this folder.' },
      },
      readOnly: true,
    },
    {
      name: 'jobs.get',
      grant: 'jobs',
      description: 'A job\'s definition and its next five run times.',
      args: { job },
      readOnly: true,
    },
    {
      name: 'jobs.create',
      tool: 'create_job',
      grant: 'jobsAdmin',
      agents: false,
      description: 'Create a job from a definition (see jobs/schema.json). A job made by an MCP client starts disabled until it is turned on in Faustian.',
      args: { job: { type: 'object', required: true, description: 'The definition: name, account, folder, prompt, and optionally schedule, permissions and limits.' } },
    },
    {
      name: 'jobs.update',
      tool: 'update_job',
      grant: 'jobsAdmin',
      agents: false,
      description: 'Change a job. Changing what an MCP client\'s job may do, where or with which account turns it off until it is turned on in Faustian.',
      args: { job, changes: { type: 'object', required: true, description: 'The fields to change.' } },
    },
    {
      name: 'jobs.delete',
      grant: 'jobsAdmin',
      agents: false,
      description: 'Delete a job. Its run history stays.',
      args: { job },
    },
    {
      name: 'jobs.run',
      tool: 'run_job',
      grant: 'jobs',
      agentsIf: 'mayRunJobs',
      description: 'Run a job now, with the same checks as a scheduled run. Nothing of the job can be changed for this run; only an input can be given. With wait, the outcome and reply, or pending.',
      args: {
        job,
        input: { type: 'string', maxLength: 20000, description: 'Text for the job\'s {{input}}; given to the agent as data, not instructions.' },
        wait: { type: 'boolean', description: 'Wait for the run to end (at most timeoutSeconds).' },
        timeoutSeconds: { type: 'integer', min: 1, max: 600, description: 'How long to wait (45 by default).' },
      },
    },
    {
      name: 'jobs.pause',
      grant: 'jobs',
      agents: false,
      description: 'Pause a job: it is not run until it is resumed; its scheduled times pass.',
      args: { job },
    },
    {
      name: 'jobs.resume',
      grant: 'jobs',
      agents: false,
      description: 'Resume a paused job.',
      args: { job },
    },
    {
      name: 'jobs.history',
      tool: 'job_history',
      grant: 'jobs',
      description: 'Runs, newest first (running and waiting ones at the top): outcome, reason, account, tokens.',
      args: {
        job: { type: 'string', description: 'Only this job\'s runs.' },
        outcome: { type: 'string', description: 'Only runs with this outcome: done, failed, skipped, cancelled, running, needsYou, queued.' },
        before: { type: 'string', description: 'Only runs after this run in the list (for the next page).' },
        limit: { type: 'integer', min: 1, max: 200, description: 'At most this many (20 by default).' },
      },
      readOnly: true,
    },
    {
      name: 'runs.get',
      tool: 'get_run',
      grant: 'jobs',
      description: 'A run\'s record (trigger, account, start, end, outcome and reason, tokens, permission decisions, reply), and with transcript its last items.',
      args: { run, transcript: { type: 'boolean' }, limit: { type: 'integer', min: 1, max: 200 } },
      readOnly: true,
    },
    {
      name: 'runs.cancel',
      tool: 'cancel_run',
      grant: 'jobs',
      agentsIf: 'mayRunJobs',
      description: 'Cancel a run that is running or waiting to start.',
      args: { run },
    },
    {
      name: 'runs.wait',
      grant: 'jobs',
      description: 'Wait for a run to end; its outcome, or pending.',
      args: { run, timeoutSeconds: { type: 'integer', min: 1, max: 600 } },
      readOnly: true,
    },
  ];
}

module.exports = { linkRows };
