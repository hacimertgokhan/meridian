/**
 * Açık tarayıcı pencerelerini listeler.
 *   npm run windows
 */
import { Meridian } from 'meridian';

await using meridian = await Meridian.launch();

const info = await meridian.info();
console.log(`meridian motoru ${info.version} · OCR dilleri: ${info.ocrLanguages.join(', ')}\n`);

for (const w of await meridian.windows()) {
  const size = `${w.bounds.width}x${w.bounds.height}`;
  console.log(`${String(w.id).padEnd(10)} ${w.process.padEnd(12)} ${size.padEnd(10)} ${w.minimized ? '(küçük) ' : ''}${w.title}`);
}
