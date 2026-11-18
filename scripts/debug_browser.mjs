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

// Busca lista de páginas
http.get(`http://127.0.0.1:${port}/json`, (res) => {
  let data = '';
  res.on('data', chunk => data += chunk);
  res.on('end', async () => {
    try {
      const targets = JSON.parse(data);
      console.log('Targets:', targets.map(t => ({ title: t.title, url: t.url })));

      const target = targets.find(t => t.url && t.url.includes('5173'));
      const wsUrl = target?.webSocketDebuggerUrl;
      if (!wsUrl) {
        console.error('No wsUrl found for localhost:5173');
        edge.kill();
        return;
      }
      console.log('Connected to target:', target.url);

      // Usa WebSocket nativo do Node 22+
      const ws = new WebSocket(wsUrl);
      ws.onopen = () => {
        ws.send(JSON.stringify({ id: 1, method: 'Console.enable' }));
        ws.send(JSON.stringify({ id: 2, method: 'Runtime.enable' }));
        ws.send(JSON.stringify({ id: 3, method: 'Page.enable' }));
      };

      ws.onmessage = (event) => {
        const msg = JSON.parse(event.data);
        if (msg.method === 'Runtime.consoleAPICalled') {
          const text = msg.params.args.map(a => a.value ?? a.description).join(' ');
          console.log(`[BROWSER CONSOLE ${msg.params.type.toUpperCase()}]`, text);
        } else if (msg.method === 'Runtime.exceptionThrown') {
          console.error('[BROWSER EXCEPTION]', msg.params.exceptionDetails);
        }
      };

      // Aguarda 4 segundos capturando logs
      await new Promise(r => setTimeout(r, 4000));
      ws.close();
      edge.kill();
      process.exit(0);
    } catch (e) {
      console.error(e);
      edge.kill();
      process.exit(1);
    }
  });
}).on('error', (e) => {
  console.error('HTTP error:', e);
  edge.kill();
  process.exit(1);
});
