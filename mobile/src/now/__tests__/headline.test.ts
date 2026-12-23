// A permission's headline from its tool kind and command, and the generic one when unsure.
import { commandKind, headlineOf, permKind } from '../headline';
import { questionOf } from '../model';
import { commandOf } from '../inbox';

const W = {
  wants: { tests: 'Testleri çalıştırmak istiyor', install: 'Paket kurmak istiyor', read: 'Dosyalara bakmak istiyor', gitRead: 'Depoya bakmak istiyor', commit: 'Commit atmak istiyor', push: 'Değişiklikleri göndermek istiyor', network: 'İnternete bağlanmak istiyor', edit: 'Bir dosyayı değiştirmek istiyor', delete: 'Bir dosyayı silmek istiyor' },
  ask: { tests: 'Testleri çalıştırsın mı?', install: 'Paket kursun mu?', read: 'Dosyalara baksın mı?', gitRead: 'Depoya baksın mı?', commit: 'Commit atsın mı?', push: 'Uzak depoya göndersin mi?', network: 'İnternete bağlansın mı?', edit: 'Dosyayı değiştirsin mi?', delete: 'Dosyayı silsin mi?' },
  note: { readOnly: 'Yalnızca okur. Dosya değiştirmez.', install: 'Paketleri indirir.', push: 'Uzak depoya gönderir.', network: 'İnternete bağlanır.', delete: 'Geri gelmeyebilir.' },
};
const perm = (detail: string, toolKind = 'execute', title = detail) => ({
  id: 'p1', kind: 'permission', title, detail, toolKind,
  options: [{ id: 'allow', label: 'Allow', kind: 'allow_once' }, { id: 'deny', label: 'Deny', kind: 'reject_once' }],
});

test('test commands, in the usual tools and with a cd before them', () => {
  for (const cmd of ['php artisan test', 'php artisan test --parallel', 'npm test', 'npm run test:unit', 'yarn test', 'pnpm test -- --watch=false', 'npx jest src/chat', 'npx vitest run',
    'pytest -q', 'python -m pytest tests/', 'go test ./...', 'cargo test', 'vendor/bin/phpunit', 'bundle exec rspec', 'cd mobile && npx jest', 'node test/run.js', 'CI=1 npm test', 'npm test 2>&1 | tail -20', 'make test']) {
    expect([cmd, commandKind(cmd)]).toEqual([cmd, 'tests']);
  }
});

test('installs, reading, git and the network', () => {
  for (const cmd of ['npm install --save zustand', 'npm ci', 'yarn add react', 'pnpm i', 'pip install requests', 'python3 -m pip install -r requirements.txt', 'composer require guzzle/guzzle', 'npx expo install expo-blur', 'cargo add serde', 'brew install jq']) {
    expect([cmd, commandKind(cmd)]).toEqual([cmd, 'install']);
  }
  for (const cmd of ['ls -la', 'cat README.md', 'rg "TODO" src', 'grep -rn foo . | head -20', 'find . -name "*.ts"', 'wc -l src/*.ts', 'sed -n 1,40p a.ts', 'pwd']) {
    expect([cmd, commandKind(cmd)]).toEqual([cmd, 'read']);
  }
  for (const cmd of ['git status', 'git diff --stat', 'git log --oneline -5', 'git -C repo show HEAD', 'git branch -a', 'git status && git diff']) {
    expect([cmd, commandKind(cmd)]).toEqual([cmd, 'gitRead']);
  }
  expect(commandKind('git add -A && git commit -m "fix"')).toBe('commit');
  expect(commandKind('git push origin main')).toBe('push');
  expect(commandKind('curl -s https://example.com/api')).toBe('network');
});

test('anything mixed, writing or unread keeps the generic headline', () => {
  for (const cmd of ['npm test && rm -rf dist', 'rm -rf node_modules', 'sudo npm test', 'cat a > b', 'echo hi >> notes.md', 'find . -name "*.tmp" -delete', 'find . -exec rm {} \\;', 'sed -i "" s/a/b/ x',
    'npm test > out.txt', 'ls $(pwd)', 'bash -c "npm test"', 'git branch -D old', 'git reset --hard', 'npm test && npm install', 'node server.js', 'make', 'git checkout main', '']) {
    expect([cmd, commandKind(cmd)]).toEqual([cmd, '']);
  }
  // Silencing output is not writing.
  expect(commandKind('ls 2>/dev/null')).toBe('read');
});

test('the tool kind names what has no command', () => {
  expect(permKind({ toolKind: 'read' }, '')).toBe('read');
  expect(permKind({ toolKind: 'search' }, '')).toBe('read');
  expect(permKind({ toolKind: 'edit' }, '')).toBe('edit');
  expect(permKind({ toolKind: 'delete' }, '')).toBe('delete');
  expect(permKind({ toolKind: 'fetch' }, '')).toBe('network');
  expect(permKind({ toolKind: 'other' }, '')).toBe('');
  expect(permKind({ toolKind: 'execute' }, 'node server.js')).toBe('');
});

test('a permission\'s headline, question and note, as Şimdi and the sheet show them', () => {
  const at = (item: ReturnType<typeof perm>) => { const q = questionOf(item); return headlineOf(q!.item, commandOf(q), W); };
  expect(at(perm('php artisan test --parallel'))).toEqual({ kind: 'tests', wants: 'Testleri çalıştırmak istiyor', ask: 'Testleri çalıştırsın mı?', note: null });
  expect(at(perm('git diff'))).toMatchObject({ kind: 'gitRead', note: { text: 'Yalnızca okur. Dosya değiştirmez.', safe: true } });
  expect(at(perm('npm install --save zustand'))).toMatchObject({ kind: 'install', note: { safe: false } });
  expect(at(perm('', 'edit', 'Edit src/theme.ts'))).toMatchObject({ kind: 'edit', wants: 'Bir dosyayı değiştirmek istiyor', note: null });
  expect(at(perm('', 'delete', 'Delete old.log'))).toMatchObject({ kind: 'delete', note: { safe: false } });
  // Not sure: the generic headline (null).
  expect(at(perm('./deploy.sh production'))).toBeNull();
  expect(at(perm('', 'other', 'Do something'))).toBeNull();
});
