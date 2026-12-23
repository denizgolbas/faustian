// The names Faustian gives its agents, in several styles. The style is the `faustian.agentNames`
// setting; "auto" follows the editor's language. Names end with a word of their own ("Temel",
// "Fritz"), since one agent may address another by that last word alone.
const vscode = require('vscode');
const i18n = require('./i18n');
/** The editor's language, or Turkish when it was asked for without a language pack (i18n.pickLanguage). */
const editorLanguage = () => (i18n.language() === 'tr' ? 'tr' : vscode.env.language);

const LISTS = {
  turkish: ['Varyemez Temel', 'Sidikli Cumali', 'Fıkracı Dursun', 'Hamsici İdris', 'Uyanık Rıza', 'Deli Recep', 'Kemençeci Hüsnü', 'Horoncu Şaban', 'Çaycı Yakup', 'Fındıkçı Osman', 'Kaptan Hamdi', 'Uzun Hasan', 'Karayağız Yaşar', 'Gazozcu Ramazan', 'Telaşlı Muhittin', 'Dalgacı Cemal', 'Tulumcu Hıdır', 'Kayıkçı Nuri', 'Muhtar Selami', 'Kuşçu Fikri', 'Lahanacı Kazım', 'Mısırcı Halil', 'Kuymakçı Hayri', 'Pestilci Zekeriya', 'Kel Mahmut', 'Kuru Ramiz', 'Gırgır Kadir', 'Ağzıgevşek Nurettin', 'Pehlivan İsmail', 'Saatçi Ömer', 'Yaylacı Ziya', 'Patlak Hakkı', 'Takvimci Sabri', 'Minibüsçü Necati', 'Bakkal Hilmi', 'Laf Ebesi Bayram', 'Kırk Yalan Kemal', 'Boşboğaz Nazım', 'Tekerlemeci Rüstem', 'Sinsi Tahsin', 'Uykucu Bekir', 'Zılgıtçı Ferhat', 'Mızıkçı Hamza', 'Çıtkırıldım Sadık', 'Turşucu Rahmi', 'Ayıboğan Yusuf', 'Hamsikoli Erol', 'Keşkekçi Ahmet', 'Fırtına Murat', 'Kaçamakçı Cafer', 'Kara Lastik Şükrü', 'Kirpi Selim', 'Tavşan Mehmet', 'Çakır Sefer', 'Düdüklü Vahit', 'Nazlı Mestan', 'Mangalcı Zeki', 'Yalancı Cevat', 'Hesapsız Ali', 'Maraba Faik'],
  english: ['Lucky Jack', 'Grumpy Fred', 'Captain Pete', 'Tinker Tom', 'Busy Bertie', 'Chatty Kate', 'Daring Dot', 'Clever Clara', 'Old Ned', 'Rusty Ray', 'Tall Sam', 'Quick Quinn', 'Nosy Nora', 'Happy Harry', 'Brave Bella', 'Cheeky Charlie', 'Witty Walter', 'Sunny Sue', 'Plucky Polly', 'Doc Dexter', 'Smiley Sid', 'Lazy Larry', 'Fancy Frank', 'Dizzy Daisy', 'Moody Morris', 'Gentle Gus', 'Bossy Betty', 'Noisy Nigel', 'Tidy Tilly', 'Clumsy Colin', 'Shy Sheila', 'Peppy Percy', 'Steady Stan', 'Wise Winnie', 'Speedy Steve', 'Merry Molly', 'Patient Pat', 'Cosy Clive', 'Fiddler Finn', 'Skipper Hal'],
  german: ['Fleißiger Fritz', 'Schlauer Hans', 'Kapitän Klaus', 'Lustige Lotte', 'Brummiger Bernd', 'Flinke Frieda', 'Tüftler Theo', 'Kluge Käthe', 'Pünktlicher Paul', 'Neugierige Nina', 'Gemütlicher Gustav', 'Wilde Wilma', 'Fröhlicher Franz', 'Stiller Stefan', 'Rasender Rudi', 'Plaudernde Paula', 'Bastler Bodo', 'Grübler Günther', 'Sparsamer Siegfried', 'Tapfere Trude', 'Dösender Detlef', 'Emsige Erna', 'Heiterer Heinz', 'Schnelle Susi', 'Ordentlicher Otto', 'Mutige Marta', 'Zerstreuter Zacharias', 'Meister Eckart', 'Onkel Ludwig', 'Tante Hedwig'],
  spanish: ['Don Pepe', 'Tía Lola', 'Capitán Paco', 'Doña Rosa', 'Tío Manolo', 'Profe Nacho', 'Abuela Carmen', 'Primo Chema', 'Maestro Julián', 'Doctor Ramiro', 'Comandante Tito', 'Señorita Paz', 'Compadre Lalo', 'Don Fermín', 'Tía Chona', 'Capitana Inés', 'Viejo Anselmo', 'Chico Beto', 'Flaco Rubén', 'Hermano Quique', 'Padrino Toño', 'Pirata Pancho', 'Marinero Joaquín', 'Cartero Andrés', 'Panadero Félix', 'Abuelo Benito', 'Tía Pilar', 'Don Tomás', 'Profesora Elena', 'Ingeniero Raúl'],
  italian: ['Zio Gino', 'Nonna Pina', 'Capitano Rocco', 'Don Peppino', 'Signor Bruno', 'Professor Aldo', 'Dottor Enzo', 'Zia Carla', 'Mastro Geppetto', 'Nonno Tonino', 'Fra Martino', 'Cugino Nino', 'Compare Turi', 'Sora Lella', 'Barbiere Figaro', 'Pescatore Salvo', 'Fornaio Beppe', 'Maestro Livio', 'Sindaco Ugo', 'Pittore Dario', 'Bersagliere Franco', 'Gondoliere Marco', 'Contessa Ida', 'Ragionier Gigi', 'Postino Mario', 'Ammiraglio Elio', 'Commissario Rino', 'Cavaliere Tullio', 'Zia Teresa', 'Notaio Ettore'],
  french: ['Tonton Marcel', 'Tata Josette', 'Capitaine Albert', 'Monsieur Gaston', 'Madame Colette', 'Docteur Lucien', 'Papy Fernand', 'Mamie Odette', 'Cousin Jojo', 'Professeur Edmond', 'Facteur Émile', 'Boulanger Firmin', 'Marin Yves', 'Maître Corbeau', 'Inspecteur Raoul', 'Père Anselme', 'Mère Suzanne', 'Commandant Léon', 'Abbé Prosper', 'Baron Hector', 'Comtesse Adèle', 'Chef Auguste', 'Mademoiselle Lili', 'Tonton Gérard', 'Sergent Gaspard', 'Vieux Marius', 'Petit Loulou', 'Grand Bastien', 'Copain Momo', 'Patron Jacques'],
  japanese: ['Taro-kun', 'Hanako-chan', 'Kenji-sensei', 'Yuki-san', 'Hiroshi-senpai', 'Sakura-chan', 'Daisuke-kun', 'Akira-san', 'Haruto-kun', 'Aoi-chan', 'Ren-senpai', 'Mei-chan', 'Sota-kun', 'Hina-san', 'Kaito-kun', 'Yui-chan', 'Riku-senpai', 'Mio-san', 'Takumi-kun', 'Emi-chan', 'Kenta-san', 'Nana-chan', 'Shota-kun', 'Rin-senpai', 'Goro-sensei', 'Ume-san', 'Jiro-kun', 'Kiku-chan', 'Saburo-sensei', 'Momo-chan'],
  mythology: ['Mephisto', 'Prometheus', 'Hermes', 'Athena', 'Apollo', 'Artemis', 'Hephaestus', 'Odin', 'Thor', 'Loki', 'Freya', 'Heimdall', 'Anubis', 'Thoth', 'Osiris', 'Isis', 'Horus', 'Gilgamesh', 'Ishtar', 'Marduk', 'Enki', 'Minerva', 'Mercury', 'Janus', 'Juno', 'Vulcan', 'Tengri', 'Umay', 'Ülgen', 'Erlik'],
};

/** The styles in the order they are offered; "auto" and "custom" are not lists of their own. */
const STYLES = ['auto', 'turkish', 'english', 'german', 'spanish', 'italian', 'french', 'japanese', 'mythology', 'custom'];

/** The list "auto" picks for an editor language such as "tr", "de" or "pt-br". */
function styleForLanguage(language) {
  const code = String(language || '').toLowerCase().split('-')[0];
  return { tr: 'turkish', de: 'german', es: 'spanish', it: 'italian', fr: 'french', ja: 'japanese' }[code] || 'english';
}

/** The names of the chosen style: your own list for "custom" (the auto list while it is empty). */
function currentNames() {
  const config = vscode.workspace.getConfiguration('faustian');
  const style = config.get('agentNames', 'auto');
  if (style === 'custom') {
    const own = (config.get('agentNamesCustom', []) || []).map((n) => String(n).trim()).filter(Boolean);
    if (own.length) { return own; }
  }
  return LISTS[style] || LISTS[styleForLanguage(editorLanguage())];
}

/** The first name of the chosen style no open chat has, or `fallback(n)` when all are taken. */
function nextName(used, fallback) {
  return currentNames().find((name) => !used.has(name)) || fallback(used.size + 1);
}

/**
 * Lets you pick a style, each shown with a few of its names, and saves it for every window.
 * @param {(key: string, ...args: any[]) => string} t
 */
async function pickStyle(t) {
  const config = vscode.workspace.getConfiguration('faustian');
  const now = config.get('agentNames', 'auto');
  const sample = (style) => (style === 'auto' ? LISTS[styleForLanguage(editorLanguage())] : style === 'custom' ? config.get('agentNamesCustom', []) : LISTS[style]).slice(0, 4).join(', ');
  const items = STYLES.map((style) => ({
    style,
    label: `${style === now ? '$(check) ' : ''}${t(`names.${style}`)}`,
    description: style === 'custom' && !config.get('agentNamesCustom', []).length ? t('namesCustomEmpty') : sample(style),
  }));
  const picked = await vscode.window.showQuickPick(items, { title: t('namesPick'), placeHolder: t('namesPickHint') });
  if (!picked) { return; }
  await config.update('agentNames', picked.style, vscode.ConfigurationTarget.Global);
  if (picked.style === 'custom') {
    const current = config.get('agentNamesCustom', []).join(', ');
    const typed = await vscode.window.showInputBox({ title: t('namesCustomTitle'), prompt: t('namesCustomPrompt'), value: current, ignoreFocusOut: true });
    if (typed !== undefined) {
      const own = [...new Set(typed.split(',').map((n) => n.trim()).filter(Boolean))];
      await config.update('agentNamesCustom', own, vscode.ConfigurationTarget.Global);
    }
  }
  vscode.window.showInformationMessage(t('namesSaved', t(`names.${picked.style}`)));
}

module.exports = { LISTS, STYLES, styleForLanguage, currentNames, nextName, pickStyle };
