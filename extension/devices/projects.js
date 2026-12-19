// Run configurations: found from a project folder (Xcode, Expo, React Native, Gradle) and saved by
// name in the project's `.faustian/runs.json`. Only files are read here; nothing is run.
const fs = require('fs');
const path = require('path');

const SKIP = new Set(['node_modules', 'Pods', 'build', 'DerivedData', '.git', '.faustian', '.expo', 'dist', '.gradle', 'vendor']);
const RUNS = path.join('.faustian', 'runs.json');

function readJson(file) { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } }
function exists(p) { try { fs.accessSync(p); return true; } catch { return false; } }
function readText(file) { try { return fs.readFileSync(file, 'utf8'); } catch { return ''; } }
function entries(dir) { try { return fs.readdirSync(dir, { withFileTypes: true }); } catch { return []; } }

/** The folder and its subfolders to `depth` levels, skipping build and dependency folders. */
function folders(root, depth) {
  const out = [root];
  if (depth <= 0) { return out; }
  for (const e of entries(root)) {
    if (!e.isDirectory() || e.name.startsWith('.') || SKIP.has(e.name) || /\.(xcodeproj|xcworkspace|app)$/.test(e.name)) { continue; }
    out.push(...folders(path.join(root, e.name), depth - 1));
  }
  return out;
}

/** The shared schemes of an Xcode project or workspace, from their files (no xcodebuild needed). */
function sharedSchemes(container) {
  return entries(path.join(container, 'xcshareddata', 'xcschemes')).filter((e) => e.name.endsWith('.xcscheme')).map((e) => e.name.replace(/\.xcscheme$/, ''));
}

/** What kind of JavaScript app a folder holds, from its package.json and app.json. */
function jsApp(dir) {
  const pkg = readJson(path.join(dir, 'package.json'));
  if (!pkg) { return null; }
  const deps = { ...(pkg.dependencies || {}), ...(pkg.devDependencies || {}) };
  const appJson = readJson(path.join(dir, 'app.json'));
  const hasConfig = !!(appJson && appJson.expo) || exists(path.join(dir, 'app.config.js')) || exists(path.join(dir, 'app.config.ts'));
  if (deps.expo || hasConfig) {
    const expo = (appJson && appJson.expo) || {};
    const scheme = Array.isArray(expo.scheme) ? expo.scheme[0] : expo.scheme;
    // A development build has expo-dev-client, or native folders of its own (prebuild was run).
    const devClient = !!deps['expo-dev-client'] || exists(path.join(dir, 'ios')) || exists(path.join(dir, 'android'));
    return { kind: 'expo', name: expo.name || pkg.name || path.basename(dir), scheme: scheme || '', devClient, bundle: (expo.ios && expo.ios.bundleIdentifier) || '', androidPackage: (expo.android && expo.android.package) || '' };
  }
  if (deps['react-native']) { return { kind: 'react-native', name: pkg.name || path.basename(dir) }; }
  return null;
}

/** True when a Gradle project has an application module (`com.android.application`). */
function gradleApp(dir) {
  for (const name of ['build.gradle', 'build.gradle.kts']) {
    if (/com\.android\.application|android\.application/.test(readText(path.join(dir, 'app', name)))) { return 'app'; }
  }
  if (!exists(path.join(dir, 'settings.gradle')) && !exists(path.join(dir, 'settings.gradle.kts'))) { return ''; }
  for (const e of entries(dir)) {
    if (!e.isDirectory()) { continue; }
    for (const name of ['build.gradle', 'build.gradle.kts']) {
      if (/com\.android\.application|android\.application/.test(readText(path.join(dir, e.name, name)))) { return e.name; }
    }
  }
  return '';
}

/** applicationId from a module's Gradle file. */
function applicationId(moduleDir) {
  for (const name of ['build.gradle', 'build.gradle.kts']) {
    const m = /applicationId\s*=?\s*["']([\w.]+)["']/.exec(readText(path.join(moduleDir, name)));
    if (m) { return m[1]; }
  }
  return '';
}

/**
 * The run configurations found in a folder and its first two levels.
 * @returns {object[]} `{name, kind, platform, folder, …}`; `folder` is the app's own folder.
 */
function detect(root) {
  const found = [];
  const jsRoots = new Set();
  for (const dir of folders(root, 2)) {
    const app = jsApp(dir);
    if (!app) { continue; }
    jsRoots.add(dir);
    if (app.kind === 'expo') {
      const build = app.devClient ? 'dev-client' : 'expo-go';
      for (const platform of ['ios', 'android']) {
        found.push({ name: `${app.name} · Expo ${platform === 'ios' ? 'iOS' : 'Android'}`, kind: 'expo', platform, folder: dir, build, scheme: app.scheme, bundle: platform === 'ios' ? app.bundle : app.androidPackage });
      }
    } else {
      const ws = entries(path.join(dir, 'ios')).find((e) => e.name.endsWith('.xcworkspace'));
      if (ws) { found.push({ name: `${app.name} · React Native iOS`, kind: 'react-native', platform: 'ios', folder: dir, workspace: path.join('ios', ws.name), scheme: ws.name.replace(/\.xcworkspace$/, '') }); }
      if (exists(path.join(dir, 'android'))) { found.push({ name: `${app.name} · React Native Android`, kind: 'react-native', platform: 'android', folder: dir, module: 'app', bundle: applicationId(path.join(dir, 'android', 'app')) }); }
    }
  }
  const insideJs = (p) => [...jsRoots].some((r) => require('../platform').isInside(p, r));
  for (const dir of folders(root, 2)) {
    // The native folders of an Expo or React Native app belong to that app's configurations.
    if (insideJs(dir)) { continue; }
    const list = entries(dir);
    const workspaces = list.filter((e) => e.name.endsWith('.xcworkspace'));
    const projects = list.filter((e) => e.name.endsWith('.xcodeproj') && !workspaces.some((w) => w.name.replace(/\.xcworkspace$/, '') === e.name.replace(/\.xcodeproj$/, '')));
    for (const e of [...workspaces, ...projects]) {
      const container = path.join(dir, e.name);
      const base = e.name.replace(/\.(xcworkspace|xcodeproj)$/, '');
      const schemes = sharedSchemes(container);
      for (const scheme of schemes.length ? schemes : [base]) {
        found.push({ name: `${scheme} · Xcode`, kind: 'xcode', platform: 'ios', folder: dir, [e.name.endsWith('.xcworkspace') ? 'workspace' : 'project']: e.name, scheme });
      }
    }
    const module = gradleApp(dir);
    if (module) { found.push({ name: `${path.basename(dir)} · Gradle`, kind: 'gradle', platform: 'android', folder: dir, module, bundle: applicationId(path.join(dir, module)) }); }
  }
  // Names stay unique, so a configuration can be picked by its name.
  const seen = new Map();
  for (const c of found) {
    const n = (seen.get(c.name) || 0) + 1;
    seen.set(c.name, n);
    if (n > 1) { c.name = `${c.name} (${path.relative(root, c.folder) || '.'})`; }
  }
  return found;
}

/** The configurations saved in a project's `.faustian/runs.json`, with folders made absolute. */
function readSaved(root) {
  const data = readJson(path.join(root, RUNS));
  if (!data || !Array.isArray(data.runs)) { return []; }
  return data.runs.filter((r) => r && typeof r.name === 'string' && typeof r.kind === 'string').map((r) => ({ ...r, folder: path.resolve(root, r.folder || '.'), saved: true }));
}

/** Saves (adds or replaces by name) a configuration in the project's `.faustian/runs.json`. */
function save(root, config) {
  const file = path.join(root, RUNS);
  const data = readJson(file) || { v: 1, runs: [] };
  if (!Array.isArray(data.runs)) { data.runs = []; }
  const { saved, ...keep } = config;
  keep.folder = path.relative(root, config.folder || root) || '.';
  if (keep.folder === '.') { delete keep.folder; }
  data.runs = [...data.runs.filter((r) => r.name !== config.name), keep];
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(data, null, 2) + '\n');
  return file;
}

/** Saved configurations first, then the found ones that have no saved one of the same name. */
function configs(root) {
  const saved = readSaved(root);
  const names = new Set(saved.map((r) => r.name));
  return [...saved, ...detect(root).filter((c) => !names.has(c.name))];
}

module.exports = { detect, readSaved, save, configs, RUNS };
