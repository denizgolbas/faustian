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
});
// Faustian is updated by installing a new release, not through VSCodium's update feed.
delete product.updateUrl;
delete product.downloadUrl;

fs.writeFileSync(file, JSON.stringify(product, null, 2));
