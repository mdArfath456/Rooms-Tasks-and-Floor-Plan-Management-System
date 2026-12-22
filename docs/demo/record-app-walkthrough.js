// Run this script with runPlaywrightCode while the app is open at http://localhost:5173/login.
const outputDir = 'C:\\Users\\arfat\\Downloads\\rust-rooms-fullstack\\rust-rooms-fullstack\\docs\\demo';

await page.getByRole('textbox', { name: 'Username' }).fill('admin');
await page.getByRole('textbox', { name: 'Password' }).fill('Admin123!');
await page.getByRole('button', { name: 'Sign in' }).click();
await page.waitForURL('**/dashboard');

const viewport = await page.evaluate(() => ({
  width: innerWidth,
  height: innerHeight,
}));
const even = (value) => Math.max(2, Math.floor(value / 2) * 2);
const scale = Math.min(1, 1280 / viewport.width);

await page.screencast.start({
  path: `${outputDir}\\app-walkthrough.webm`,
  size: {
    width: even(viewport.width * scale),
    height: even(viewport.height * scale),
  },
});

try {
  await page.screencast.showActions();
  await page.screencast.showChapter('Admin dashboard');
  await page.screenshot({ path: `${outputDir}\\02-dashboard.png`, fullPage: true });
  await page.waitForTimeout(1200);

  await page.screencast.showChapter('Floor plan');
  await page.getByRole('link', { name: 'Floor plan', exact: true }).click();
  await page.waitForURL('**/floor-plan');
  await page.screenshot({ path: `${outputDir}\\03-floor-plan.png`, fullPage: true });
  await page.waitForTimeout(1200);

  await page.screencast.showChapter('Kanban board');
  await page.getByRole('link', { name: 'Kanban board', exact: true }).click();
  await page.waitForURL('**/kanban');
  await page.screenshot({ path: `${outputDir}\\04-kanban-board.png`, fullPage: true });
  await page.waitForTimeout(1200);

  await page.screencast.showChapter('Room management');
  await page.getByRole('link', { name: 'Rooms', exact: true }).click();
  await page.waitForURL('**/rooms');
  await page.screenshot({ path: `${outputDir}\\05-rooms.png`, fullPage: true });
  await page.waitForTimeout(1200);

  await page.screencast.showChapter('Task management');
  await page.getByRole('link', { name: 'Task management', exact: true }).click();
  await page.waitForURL('**/tasks');
  await page.screenshot({ path: `${outputDir}\\06-task-management.png`, fullPage: true });
  await page.waitForTimeout(1200);
} finally {
  await page.screencast.stop();
}
