/**
 * Google oturumunu bir tarayıcıda açıp BAŞKA bir tarayıcıya taşır.
 *
 *   npm run transfer -- --email kullanici@gmail.com --password şifre
 *   npm run transfer -- -e ... -p ... --from edge --to chrome
 *
 * Akış:
 *   1. Kaynak tarayıcıyı (kontrollü, debug portlu) açar.
 *   2. Meridian ile EKRANDAN Google'a giriş yapar (DOM yok).
 *   3. Oturum çerezlerini CDP ile çözülmüş olarak dışa aktarır (httpOnly dahil).
 *   4. Hedef tarayıcıyı açıp çerezleri enjekte eder.
 *   5. Hedefte hesap sayfasını açıp oturumun gerçekten taşındığını doğrular.
 *
 * Çerezler tarayıcının kendi şifre çözümüyle alınır; disk şifrelemesi (app-bound)
 * bu yolda sorun olmaz.
 */
import { writeFileSync } from 'node:fs';

import { Meridian, type BrowserKind, type CdpCookie } from 'meridian';

import { credentials, parseCli } from './lib/args.js';
import { loginGoogle } from './lib/google-login.js';

const cli = parseCli({
  from: { type: 'string', default: 'edge' },
  to: { type: 'string', default: 'chrome' },
  save: { type: 'string' },
});
const { email, password } = await credentials(cli);
const from = cli.from as BrowserKind;
const to = cli.to as BrowserKind;

// Hangi alan adlarının çerezleri taşınacak (Google oturumu için yeterlisi).
const DOMAINS = ['google.com', 'youtube.com'];
// Oturumun taşındığını gösteren kilit çerezler.
const KEY_COOKIES = ['SID', 'HSID', 'SSID', 'APISID', 'SAPISID', '__Secure-1PSID', '__Secure-3PSID', 'LSID'];

await using meridian = await Meridian.launch();

// 1–3: kaynakta giriş + dışa aktarma
console.log(`\n» kaynak tarayıcı açılıyor: ${from}`);
const src = await meridian.launchBrowser({ browser: from, url: 'about:blank' });
await src.window.highlight('active');
await loginGoogle(src.window, { email, password });

const cookies = await src.browser.getCookies(DOMAINS);
reportCookies(cookies);
if (!cookies.some((c) => KEY_COOKIES.includes(c.name))) {
  await src.window.highlight('error');
  throw new Error('Oturum çerezleri bulunamadı — giriş tamamlanmamış olabilir.');
}
await src.window.highlight('success');

if (cli.save) {
  writeFileSync(cli.save as string, JSON.stringify(cookies, null, 2));
  console.log(`\n${cookies.length} çerez kaydedildi: ${cli.save}`);
}

// 4–5: hedefe enjekte + doğrula
console.log(`\n» hedef tarayıcı açılıyor: ${to}`);
const dst = await meridian.launchBrowser({ browser: to, url: 'about:blank' });
await dst.window.highlight('active');
await dst.browser.setCookies(cookies);

console.log('  çerezler enjekte edildi, hesap sayfası açılıyor…');
await dst.browser.navigate('https://myaccount.google.com/');
await dst.window.waitForIdle({ timeout: 20_000 });

const signedIn = await dst.window.waitForText('Kişisel bilgiler', { timeout: 15_000 }).catch(() => null);
const signedInEn = signedIn ? null : await dst.window.waitForText('Personal info', { timeout: 3_000 }).catch(() => null);

if (signedIn || signedInEn) {
  await dst.window.highlight('success');
  console.log(`\n✓ oturum ${from} → ${to} taşındı. Hedef tarayıcı ${email} ile açık.`);
} else {
  await dst.window.highlight('error');
  console.log('\n✗ hedefte oturum doğrulanamadı. Çerezler enjekte edildi ama hesap sayfası giriş istedi.');
}

console.log('\nTarayıcıları açık bıraktım. Kapatmak için bu betiği sonlandırın (Ctrl+C) ya da pencereleri kapatın.');
await new Promise(() => {}); // açık tut

// ------------------------------------------------------------------ yardımcı

function reportCookies(cookies: CdpCookie[]): void {
  const key = cookies.filter((c) => KEY_COOKIES.includes(c.name)).map((c) => c.name);
  console.log(`\n  ${cookies.length} çerez alındı (${DOMAINS.join(', ')})`);
  console.log(`  oturum çerezleri: ${key.length ? key.join(', ') : '(yok)'}`);
}
