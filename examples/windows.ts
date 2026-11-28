/**
 * Açık tarayıcı pencerelerini listeler.
 *   npm run windows
 */
import { Merhan } from 'merhan';

await using merhan = await Merhan.launch();

const info = await merhan.info();
console.log(`merhan motoru ${info.version} · OCR dilleri: ${info.ocrLanguages.join(', ')}\n`);

for (const w of await merhan.windows()) {
  const size = `${w.bounds.width}x${w.bounds.height}`;
  console.log(`${String(w.id).padEnd(10)} ${w.process.padEnd(12)} ${size.padEnd(10)} ${w.minimized ? '(küçük) ' : ''}${w.title}`);
}
