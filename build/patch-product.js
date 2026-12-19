// Rebrands the editor's product.json: name, data directories, links. Usage: patch-product.js <product.json> <version>
const fs = require('fs');

const [file, version] = process.argv.slice(2);
const product = JSON.parse(fs.readFileSync(file, 'utf8'));

Object.assign(product, {
  nameShort: 'Faustian',
  nameLong: 'Faustian',
  applicationName: 'faustian',
  // Extensions and settings live apart from VSCodium and VS Code.
  dataFolderName: '.faustian-editor',
  darwinBundleIdentifier: 'dev.faustian.editor',
  urlProtocol: 'faustian',
  linuxIconName: 'faustian',
  reportIssueUrl: 'https://github.com/__REPO__/issues/new',
  licenseUrl: 'https://github.com/__REPO__/blob/main/LICENSE',
  faustianVersion: version,
  // Windows: the mutex setup waits on, the folder and registry names, and the AppUserModelID that
  // groups the taskbar and names notifications (it matches the installer's shortcuts).
  win32MutexName: 'faustian',
  win32DirName: 'Faustian',
  win32NameVersion: 'Faustian',
  win32RegValueName: 'Faustian',
  win32AppUserModelId: 'Faustian.Faustian',
  win32ShellNameShort: 'Faustian',
  win32TunnelServiceMutex: 'faustian-tunnelservice',
  win32TunnelMutex: 'faustian-tunnel',
  win32x64UserAppId: '{{81BC9877-C6D8-4146-AACE-6796C4183BAC}',
  win32arm64UserAppId: '{{0E217018-4E84-4761-8884-716EE737198D}',
});
// Faustian is updated by installing a new release, not through VSCodium's update feed.
delete product.updateUrl;
delete product.downloadUrl;

fs.writeFileSync(file, JSON.stringify(product, null, 2));
