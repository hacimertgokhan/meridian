/**
 * Fareyle bir tarayıcı penceresi seçip içindeki yazıları okur.
 * Hiçbir yere tıklamaz ya da yazmaz.
 *   npm run pick
 */
import { Merhan, isMerhanError } from 'merhan';

await using merhan = await Merhan.launch();

console.log('Bir tarayıcı penceresinin üzerine gelin ve tıklayın (Esc = iptal)…');
try {
  const win = await merhan.pickWindow({ timeout: 60_000 });
  await win.highlight('active');
  console.log(`\nSeçildi: ${win.title}  (kimlik ${win.id})\n`);

  const page = await win.read({ lang: 'tr' });
  for (const line of page.lines.slice(0, 20)) console.log(`  ${line.text}`);
  console.log(`\n${page.lines.length} satır okundu. Bu pencereye kodda şöyle bağlanabilirsiniz:`);
  console.log(`  await merhan.window(${win.id})`);

  await new Promise((r) => setTimeout(r, 1500)); // işaret biraz görünsün
} catch (e) {
  if (isMerhanError(e, 'CANCELLED')) console.log('İptal edildi.');
  else throw e;
}
