// SPDX-License-Identifier: GPL-3.0-or-later
// Exercise the actual stdio MCP transport and record response bytes for the 1k/993/7 retry path.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { once } from 'node:events';
import { writeFile } from 'node:fs/promises';

const child = spawn('cargo', ['run', '--quiet', '--locked', '-p', 'sculta-mcp', '--bin', 'sculta-mcp'], {
  stdio: ['pipe', 'pipe', 'pipe'],
});
const closePromise = once(child, 'close');
const lines = createInterface({ input: child.stdout });
const pending = [];
const queued = [];
let stderr = '';
child.stderr.setEncoding('utf8').on('data', chunk => { stderr += chunk; });
lines.on('line', line => {
  const waiter = pending.shift();
  if (waiter) waiter(line);
  else queued.push(line);
});
async function nextLine() {
  if (queued.length) return queued.shift();
  return new Promise((resolve, reject) => {
    pending.push(resolve);
    child.once('error', reject);
  });
}
let rpcId = 0;
let toolCalls = 0;
let responseBytes = 0;
async function callTool(name, arguments_, includeInBudget = true) {
  const id = ++rpcId;
  if (includeInBudget) toolCalls++;
  child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method: 'tools/call', params: { name, arguments: arguments_ } })}\n`);
  const line = await nextLine();
  if (includeInBudget) responseBytes += Buffer.byteLength(line, 'utf8');
  const response = JSON.parse(line);
  if (response.error) throw new Error(`${name} RPC error: ${JSON.stringify(response.error)}`);
  const result = response.result;
  if (result?.isError) throw new Error(`${name} tool error: ${result.content?.[0]?.text}`);
  return result.content?.[0]?.text ?? '';
}
try {
  const objects = Array.from({ length: 1000 }, (_, i) => ({
    id: `part:Road_${String(i).padStart(4, '0')}`,
    name: `Road_${String(i).padStart(4, '0')}`,
  }));
  const sceneScript = objects.map(object => `${object.name}=box(1,1,1)`).join('\n');
  // Fixture creation response is intentionally outside the repeated batch workflow budget.
  await callTool('eval', { code: sceneScript }, false);
  await callTool('ss_sync', { locked_ids: objects.slice(993).map(object => object.id) });
  const first = JSON.parse(await callTool('ss_batch', { request: {
    operation_id: 'ci-bench-initial', idempotency_key: 'ci-bench-initial', dry_run: false,
    select: { ids: objects.map(object => object.id) },
    action: { kind: 'apply_preset', preset: 'ASPHALT_WET_OLD', overrides: { roughness: 0.68 } },
  } }));
  if (first.matched !== 1000 || first.succeeded !== 993 || first.failed !== 7 || !first.cursor) {
    throw new Error(`Unexpected first batch: ${JSON.stringify(first)}`);
  }
  const page = JSON.parse(await callTool('ss_failures', { cursor: first.cursor, offset: 0, limit: 100 }));
  if (page.count !== 7) throw new Error(`Expected 7 failure records, got ${page.count}`);
  const failedIds = page.failures.map(f => f.object_id);
  await callTool('ss_sync', { locked_ids: [] });
  const retry = JSON.parse(await callTool('ss_batch', { request: {
    operation_id: 'ci-bench-retry', idempotency_key: 'ci-bench-retry', retry_of: first.operation_id, dry_run: false,
    select: { ids: failedIds },
    action: { kind: 'apply_preset', preset: 'ASPHALT_WET_OLD', overrides: { roughness: 0.68 } },
  } }));
  if (retry.matched !== 7 || retry.succeeded !== 7 || retry.failed !== 0) {
    throw new Error(`Unexpected retry: ${JSON.stringify(retry)}`);
  }
  const bytes = responseBytes;
  const result = {
    scenario: '1000_objects_993_success_7_failed_then_failed_only_retry',
    candidate_objects: 1000,
    initial_succeeded: first.succeeded,
    initial_failed: first.failed,
    retried_objects: retry.matched,
    retry_succeeded: retry.succeeded,
    mcp_tool_calls: toolCalls,
    response_json_bytes: bytes,
    rough_token_estimate_bytes_div_4: Math.ceil(bytes / 4),
    token_estimate_note: 'Approximation only; measured complete JSON-RPC response line bytes divided by four',
  };
  console.log(`SS_MCP_BENCH ${JSON.stringify(result)}`);
  if (process.env.SS_BENCH_JSON) await writeFile(process.env.SS_BENCH_JSON, `${JSON.stringify(result, null, 2)}\n`);
} catch (error) {
  child.kill('SIGTERM');
  throw new Error(`${error.message}\nMCP stderr:\n${stderr}`);
} finally {
  child.stdin.end();
}
const [code] = await closePromise;
if (code !== 0) throw new Error(`sculta-mcp exited with ${code}\n${stderr}`);
