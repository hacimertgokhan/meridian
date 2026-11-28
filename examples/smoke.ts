/**
 * Duman testi — yalnızca okur, hiçbir yere tıklamaz/yazmaz.
 *   npx tsx examples/smoke.ts
 */
import { Meridian, isMeridianError } from 'meridian';

await using meridian = await Meridian.launch();
const list = await meridian.windows();
console.log('pencereler:', list.map((w) => `${w.id} ${w.process}`).join(' | '));

const win = await meridian.window({ process: 'chrome', title: /RabbitMQ/ });
console.log('bağlandı:', win.id, win.title);

await win.highlight('active');
const t = performance.now();
const hits = await win.findText('Queues');
console.log(`findText ${Math.round(performance.now() - t)}ms →`, hits.slice(0, 3));

const shot = await win.screenshot();
console.log('screenshot:', shot.width, 'x', shot.height, 'png bayt:', shot.png?.length);

// Koruma: pencere dışındaki nokta girdi göndermeden reddedilmeli
try {
  await win.click({ x: 99_999, y: 10 });
  console.log('HATA: pencere dışı tıklama reddedilmedi');
} catch (e) {
  console.log('pencere dışı tıklama reddedildi:', isMeridianError(e) ? e.code : e);
}

// Olmayan pencere
try {
  await meridian.window(1);
} catch (e) {
  console.log('olmayan pencere:', isMeridianError(e) ? e.code : e);
}

// Seçici zaman aşımı (kimse tıklamazsa)
try {
  await meridian.pickWindow({ timeout: 800 });
} catch (e) {
  console.log('seçici:', isMeridianError(e) ? e.code : e);
}

for (const state of ['paused', 'success', 'error'] as const) {
  await win.highlight(state);
  await new Promise((r) => setTimeout(r, 400));
}
await win.unhighlight();
console.log('tamam');
