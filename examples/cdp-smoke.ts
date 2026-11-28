/**
 * CDP tesisatı testi — giriş YAPMAZ.
 * Kontrollü bir Edge açar, test çerezi yazar, kontrollü bir Chrome'a taşır,
 * geri okur. "Oturumu başka tarayıcıya taşıma" tesisatını kanıtlar.
 *
 *   npx tsx examples/cdp-smoke.ts
 */
import { Meridian, ControlledBrowser, type CdpCookie } from 'meridian';

await using meridian = await Meridian.launch();

console.log('kontrollü Edge açılıyor…');
const { window: edgeWin, browser: edge } = await meridian.launchBrowser({ browser: 'edge', url: 'https://example.com/' });
console.log('  pencere:', edgeWin.id, edgeWin.title, '| bounds', edgeWin.info.bounds);
await edgeWin.highlight('active');

// example.com alanına test çerezi yaz
const probe: CdpCookie = {
  name: 'meridian_probe',
  value: 'merhaba-' + Date.now(),
  domain: '.example.com',
  path: '/',
  expires: Math.floor(Date.now() / 1000) + 3600,
  size: 0,
  httpOnly: true,
  secure: true,
  session: false,
  sameSite: 'None',
  sourceScheme: 'Secure',
};
await edge.setCookies([probe]);

const exported = await edge.getCookies(['example.com']);
console.log('Edge çerezleri (example.com):', exported.map((c) => `${c.name}=${c.value}`));

let chrome: ControlledBrowser | undefined;
try {
  console.log('\nkontrollü Chrome açılıyor ve çerezler enjekte ediliyor…');
  const launched = await meridian.launchBrowser({ browser: 'chrome', url: 'https://example.com/' });
  chrome = launched.browser;
  await launched.window.highlight('success');
  await chrome.setCookies(exported);

  const back = await chrome.getCookies(['example.com']);
  const ok = back.some((c) => c.name === 'meridian_probe' && c.value === probe.value);
  console.log('Chrome çerezleri (example.com):', back.map((c) => `${c.name}=${c.value}`));
  console.log(ok ? '\n✓ çerez başarıyla taşındı' : '\n✗ çerez taşınamadı');
} catch (e) {
  console.log('Chrome yok ya da açılamadı:', e instanceof Error ? e.message : e);
}

await new Promise((r) => setTimeout(r, 1500));
await edge.close();
await chrome?.close();
