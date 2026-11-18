import { spawn } from 'child_process';
import http from 'http';
import fs from 'fs';

const edgePath = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
const port = 9222;

const edge = spawn(edgePath, [
  '--headless',
  `--remote-debugging-port=${port}`,
  '--window-size=1280,800',
  '--disable-gpu',
  '--no-sandbox',
  'http://localhost:5173/',
]);

await new Promise(r => setTimeout(r, 2000));

http.get(`http://127.0.0.1:${port}/json`, (res) => {
  let data = '';
  res.on('data', chunk => data += chunk);
  res.on('end', async () => {
    try {
      const targets = JSON.parse(data);
      const target = targets.find(t => t.url && t.url.includes('5173'));
      const ws = new WebSocket(target.webSocketDebuggerUrl);

      ws.onopen = () => {
        ws.send(JSON.stringify({ id: 1, method: 'Page.enable' }));
        ws.send(JSON.stringify({ id: 2, method: 'Runtime.enable' }));
      };

      await new Promise(r => setTimeout(r, 1500));

      // Clica no botão demo
      ws.send(JSON.stringify({
        id: 5,
        method: 'Runtime.evaluate',
        params: { expression: `document.getElementById('btn-demo-rom').click();` }
      }));

      // Também remove o overlay de áudio para vermos a imagem limpa
      ws.send(JSON.stringify({
        id: 6,
        method: 'Runtime.evaluate',
        params: { expression: `document.getElementById('audio-overlay').classList.add('hidden');` }
      }));

      await new Promise(r => setTimeout(r, 2000));

      ws.send(JSON.stringify({
        id: 10,
        method: 'Page.captureScreenshot',
        params: { format: 'png' }
      }));

      ws.onmessage = (event) => {
        const msg = JSON.parse(event.data);
        if (msg.id === 10 && msg.result?.data) {
          const buffer = Buffer.from(msg.result.data, 'base64');
          fs.writeFileSync('c:\\Users\\WallaceSousa\\Desktop\\NativeWebEmulator\\screenshot_demo.png', buffer);
          console.log('Screenshot Demo salvo com sucesso! Tamanho:', buffer.length);
          ws.close();
          edge.kill();
          process.exit(0);
        }
      };
    } catch (e) {
      console.error(e);
      edge.kill();
      process.exit(1);
    }
  });
});
