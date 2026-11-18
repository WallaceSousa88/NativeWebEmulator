import { spawn } from 'child_process';
import http from 'http';

const edgePath = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';
const port = 9222;

const edge = spawn(edgePath, [
  '--headless',
  `--remote-debugging-port=${port}`,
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
        ws.send(JSON.stringify({ id: 1, method: 'Console.enable' }));
        ws.send(JSON.stringify({ id: 2, method: 'Runtime.enable' }));
        ws.send(JSON.stringify({ id: 3, method: 'Page.enable' }));
      };

      ws.onmessage = (event) => {
        const msg = JSON.parse(event.data);
        if (msg.method === 'Runtime.consoleAPICalled') {
          const text = msg.params.args.map(a => a.value ?? a.description).join(' ');
          console.log(`[BROWSER LOG]`, text);
        } else if (msg.method === 'Runtime.exceptionThrown') {
          console.error('[BROWSER EXCEPTION]', msg.params.exceptionDetails);
        }
      };

      // Aguarda 1.5s para boot inicial
      await new Promise(r => setTimeout(r, 1500));

      console.log('--- Clicando em btn-demo-rom ---');
      ws.send(JSON.stringify({
        id: 10,
        method: 'Runtime.evaluate',
        params: {
          expression: `document.getElementById('btn-demo-rom').click();`,
          userGesture: true,
        }
      }));

      // Aguarda mais 3s rodando frames
      await new Promise(r => setTimeout(r, 3000));

      // Inspeciona estado do DOM
      ws.send(JSON.stringify({
        id: 11,
        method: 'Runtime.evaluate',
        params: {
          expression: `JSON.stringify({
            status: document.getElementById('val-rom-status').textContent,
            fps: document.getElementById('val-fps').textContent,
            pc: document.getElementById('dbg-pc').textContent,
            op: document.getElementById('dbg-op-disp').textContent
          })`,
          returnByValue: true,
        }
      }));

      await new Promise(r => setTimeout(r, 1000));
      ws.close();
      edge.kill();
      process.exit(0);
    } catch (e) {
      console.error(e);
      edge.kill();
      process.exit(1);
    }
  });
});
