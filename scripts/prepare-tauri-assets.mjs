import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const projectRoot = path.resolve(__dirname, '..');

const iconDir = path.join(projectRoot, 'src-tauri', 'icons');
const sourceAssetsDir = path.join(projectRoot, 'desktop-runtime', 'frontend', 'dist', 'assets');
const targetIconPath = path.join(iconDir, 'icon.ico');

if (!fs.existsSync(sourceAssetsDir)) {
  console.error(`Missing assets directory: ${sourceAssetsDir}`);
  console.error('Run `pnpm desktop:prepare-runtime` first.');
  process.exit(1);
}

const sourceIcoFile = fs
  .readdirSync(sourceAssetsDir)
  .find((fileName) => fileName.toLowerCase().endsWith('.ico'));

if (!sourceIcoFile) {
  console.error(`No .ico file found in ${sourceAssetsDir}`);
  process.exit(1);
}

await fsp.mkdir(iconDir, { recursive: true });
await fsp.copyFile(path.join(sourceAssetsDir, sourceIcoFile), targetIconPath);

console.log(`Prepared Tauri icon at ${targetIconPath}`);
