import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const projectRoot = path.resolve(__dirname, '..');
const runtimeRoot = path.join(projectRoot, 'desktop-runtime');

const requiredPaths = [
  { path: path.join(projectRoot, 'dist', 'index.js'), label: 'backend build (dist/index.js)' },
  {
    path: path.join(projectRoot, 'frontend', 'dist', 'index.html'),
    label: 'frontend build (frontend/dist/index.html)',
  },
  { path: path.join(projectRoot, 'mcp_settings.json'), label: 'default settings (mcp_settings.json)' },
  { path: path.join(projectRoot, 'servers.json'), label: 'market data (servers.json)' },
];

for (const item of requiredPaths) {
  if (!fs.existsSync(item.path)) {
    console.error(`Missing required artifact: ${item.label}`);
    console.error('Run `pnpm build` before packaging the desktop app.');
    process.exit(1);
  }
}

await fsp.rm(runtimeRoot, { recursive: true, force: true });
await fsp.mkdir(runtimeRoot, { recursive: true });

const copyTargets = [
  { from: path.join(projectRoot, 'dist'), to: path.join(runtimeRoot, 'dist') },
  { from: path.join(projectRoot, 'frontend', 'dist'), to: path.join(runtimeRoot, 'frontend', 'dist') },
  { from: path.join(projectRoot, 'locales'), to: path.join(runtimeRoot, 'locales') },
  { from: path.join(projectRoot, 'mcp_settings.json'), to: path.join(runtimeRoot, 'mcp_settings.json') },
  { from: path.join(projectRoot, 'servers.json'), to: path.join(runtimeRoot, 'servers.json') },
];

for (const target of copyTargets) {
  await fsp.cp(target.from, target.to, { recursive: true });
}

const packageJsonPath = path.join(projectRoot, 'package.json');
const packageJson = JSON.parse(await fsp.readFile(packageJsonPath, 'utf8'));
const desktopPackageJson = {
  name: packageJson.name,
  version: packageJson.version,
  type: packageJson.type,
};
await fsp.writeFile(
  path.join(runtimeRoot, 'package.json'),
  `${JSON.stringify(desktopPackageJson, null, 2)}\n`,
  'utf8',
);

console.log(`Desktop runtime prepared at ${runtimeRoot}`);
