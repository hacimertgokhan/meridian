/**
 * Açık tarayıcı pencerelerini listeler.
 *   npm run windows
 */
import { Seyir } from 'seyir';

await using seyir = await Seyir.launch();

const info = await seyir.info();
console.log(`seyir motoru ${info.version} · OCR dilleri: ${info.ocrLanguages.join(', ')}\n`);

for (const w of await seyir.windows()) {
  const size = `${w.bounds.width}x${w.bounds.height}`;
  console.log(`${String(w.id).padEnd(10)} ${w.process.padEnd(12)} ${size.padEnd(10)} ${w.minimized ? '(küçük) ' : ''}${w.title}`);
}
