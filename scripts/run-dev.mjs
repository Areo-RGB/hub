/**
 * Dev orchestrator: starts the backend, waits until PORT accepts TCP, then starts Vite.
 * Avoids concurrently + nested `pnpm` on Windows (subprocess often never binds or logs).
 */
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import process from 'node:process';
import dotenv from 'dotenv';
import waitOn from 'wait-on';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
dotenv.config({ path: path.join(root, '.env') });

const port = String(process.env.PORT || '3000').trim();
const inspect = process.argv.includes('--inspect');

const shell = process.platform === 'win32';
const backendArgs = ['exec', 'tsx', 'watch', 'src/index.ts'];
if (inspect) {
  backendArgs.push('--inspect');
}

const backend = spawn('pnpm', backendArgs, {
  cwd: root,
  stdio: 'inherit',
  shell,
});

let vite = null;
let shuttingDown = false;

function shutdown(code = 0) {
  if (shuttingDown) {
    return;
  }
  shuttingDown = true;
  try {
    vite?.kill('SIGTERM');
  } catch {
    // ignore
  }
  try {
    backend.kill('SIGTERM');
  } catch {
    // ignore
  }
  setTimeout(() => process.exit(code), 400);
}

process.on('SIGINT', () => shutdown(0));
process.on('SIGTERM', () => shutdown(0));

backend.on('error', (err) => {
  console.error('[dev] failed to start backend:', err);
  shutdown(1);
});

backend.on('exit', (code, signal) => {
  if (shuttingDown) {
    return;
  }
  console.error('[dev] backend exited unexpectedly', { code, signal });
  try {
    vite?.kill('SIGTERM');
  } catch {
    // ignore
  }
  process.exit(code ?? 1);
});

(async () => {
  try {
    console.info(`[dev] Waiting for backend at tcp:127.0.0.1:${port}...`);
    await waitOn({
      resources: [`tcp:127.0.0.1:${port}`],
      timeout: 120_000,
      interval: 300,
    });
  } catch (e) {
    console.error(
      '[dev] Timed out waiting for backend (check backend logs above for startup errors).',
      e?.message || e,
    );
    shutdown(1);
    return;
  }

  vite = spawn('pnpm', ['exec', 'vite'], {
    cwd: path.join(root, 'frontend'),
    stdio: 'inherit',
    shell,
  });

  vite.on('error', (err) => {
    console.error('[dev] failed to start Vite:', err);
    shutdown(1);
  });

  vite.on('exit', (code) => {
    if (shuttingDown) {
      return;
    }
    shutdown(code ?? 0);
  });
})();
