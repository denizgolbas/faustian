// The app reads the hub's crypto vectors (extension/test/remote-vectors.json) to check its own
// crypto at start (src/link/selftest.ts), so Metro must see that folder.
const path = require('path');
const { getDefaultConfig } = require('expo/metro-config');

const config = getDefaultConfig(__dirname);
config.watchFolders = [...(config.watchFolders || []), path.resolve(__dirname, '../extension/test')];
module.exports = config;
