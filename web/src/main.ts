import * as fflate from 'fflate';
import { WasmHost } from './core/WasmHost';
import { SnesHost } from './core/SnesHost';
import { WebGL2Renderer } from './renderer/WebGL2Renderer';
import { AudioController } from './audio/AudioController';
import { InputManager } from './input/InputManager';
import { createSnesDemoRom } from './core/DemoRom';

const FRAME_DURATION_MS = 1000 / 60.0988;

class EmulatorApplication {
  private step0Host: WasmHost;
  private snesHost: SnesHost;
  private activeCore: 'snes' | 'step0' = 'step0';

  private renderer!: WebGL2Renderer;
  private audioController: AudioController;
  private inputManager: InputManager;

  // UI Elements
  private canvas: HTMLCanvasElement;
  private canvasContainer: HTMLElement;
  private dropOverlay: HTMLElement;
  private selectCore: HTMLSelectElement;
  private fileRomInput: HTMLInputElement;
  private btnDemoRom: HTMLButtonElement;
  private btnPause: HTMLButtonElement;
  private btnReset: HTMLButtonElement;
  private btnToggleCrt: HTMLButtonElement;
  private btnToggleAudio: HTMLButtonElement;
  private btnFullscreen: HTMLButtonElement;
  private crtStatusLabel: HTMLElement;
  private audioStatusLabel: HTMLElement;
  private valRomStatus: HTMLElement;
  private fpsBadge: HTMLElement;
  private valInputDevice: HTMLElement;

  // Frame pacing & FPS
  private lastTime: number = 0;
  private accumulatorMs: number = 0;
  private frameCount: number = 0;
  private fpsUpdateTimer: number = 0;
  private currentFps: number = 60;

  private snesReady: boolean = false;
  private step0Ready: boolean = false;
  private audioBootstrapped: boolean = false;
  private isPaused: boolean = false;
  private currentRomKey: string | null = null;
  private lastSramSaveTime: number = 0;

  constructor() {
    this.canvas = document.getElementById('emulator-canvas') as HTMLCanvasElement;
    this.canvasContainer = document.getElementById('canvas-container') as HTMLElement;
    this.dropOverlay = document.getElementById('drop-overlay') as HTMLElement;
    this.selectCore = document.getElementById('select-core') as HTMLSelectElement;
    this.fileRomInput = document.getElementById('file-rom') as HTMLInputElement;
    this.btnDemoRom = document.getElementById('btn-demo-rom') as HTMLButtonElement;
    this.btnPause = document.getElementById('btn-pause') as HTMLButtonElement;
    this.btnReset = document.getElementById('btn-reset') as HTMLButtonElement;
    this.btnToggleCrt = document.getElementById('btn-toggle-crt') as HTMLButtonElement;
    this.btnToggleAudio = document.getElementById('btn-toggle-audio') as HTMLButtonElement;
    this.btnFullscreen = document.getElementById('btn-fullscreen') as HTMLButtonElement;
    this.crtStatusLabel = document.getElementById('crt-status') as HTMLElement;
    this.audioStatusLabel = document.getElementById('audio-status') as HTMLElement;
    this.valRomStatus = document.getElementById('val-rom-status') as HTMLElement;
    this.fpsBadge = document.getElementById('fps-badge') as HTMLElement;
    this.valInputDevice = document.getElementById('val-input-device') as HTMLElement;

    this.step0Host = new WasmHost();
    this.snesHost = new SnesHost();
    this.audioController = new AudioController();
    this.inputManager = new InputManager();

    this.setupUI();
  }

  public async start(): Promise<void> {
    try {
      await this.step0Host.init('/wasm/step0_mock_core.wasm');
      this.step0Ready = true;
    } catch (err) {
      console.error('[App] Step0 falhou:', err);
    }

    try {
      await this.snesHost.init('/wasm/snes_core.wasm');
      this.snesReady = true;
    } catch (err) {
      console.error('[App] SNES Core falhou:', err);
      this.valRomStatus.textContent = 'Falha ao carregar SNES Core';
    }

    if (!this.step0Ready && !this.snesReady) {
      alert('Falha crítica: nenhum core Wasm carregado.');
      return;
    }

    const dims = this.snesReady ? this.snesHost.getDimensions() : { width: 256, height: 224 };
    try {
      this.renderer = new WebGL2Renderer(this.canvas, dims.width, dims.height);
    } catch (err) {
      alert(`WebGL2 não disponível: ${err}`);
      return;
    }

    this.activeCore = this.step0Ready ? 'step0' : 'snes';
    this.selectCore.value = this.activeCore;
    this.valRomStatus.textContent = 'Aguardando ROM...';

    this.lastTime = performance.now();
    this.fpsUpdateTimer = this.lastTime;
    requestAnimationFrame((t) => this.loop(t));
  }

  private async ensureAudioStarted(): Promise<void> {
    if (this.audioBootstrapped) {
      await this.audioController.resume();
      return;
    }
    this.audioBootstrapped = true;
    try {
      await this.audioController.init();
      await this.audioController.resume();
      this.audioStatusLabel.textContent = this.audioController.muted ? 'MUTADO' : 'ATIVO';
    } catch {
      this.audioStatusLabel.textContent = 'INDISPONÍVEL';
    }
  }

  private setupUI(): void {
    // Auto-ativa áudio na primeira interação do usuário
    const bootstrapAudio = () => {
      void this.ensureAudioStarted();
    };
    window.addEventListener('pointerdown', bootstrapAudio, { once: true });
    window.addEventListener('keydown', bootstrapAudio, { once: true });

    // Pause / Resume
    this.btnPause.addEventListener('click', () => {
      this.setPaused(!this.isPaused);
    });

    // Reset
    this.btnReset.addEventListener('click', () => {
      if (this.activeCore === 'snes' && this.snesReady && this.snesHost.isRomLoaded()) {
        this.snesHost.reset();
        this.setPaused(false);
        this.accumulatorMs = 0;
      }
    });

    // Toggle CRT
    this.btnToggleCrt.addEventListener('click', () => {
      if (!this.renderer) return;
      this.renderer.crtEnabled = !this.renderer.crtEnabled;
      this.crtStatusLabel.textContent = this.renderer.crtEnabled ? 'LIGADO' : 'DESLIGADO';
    });

    // Toggle Audio
    this.btnToggleAudio.addEventListener('click', async () => {
      await this.ensureAudioStarted();
      const isMuted = this.audioController.toggleMute();
      this.audioStatusLabel.textContent = isMuted ? 'MUTADO' : 'ATIVO';
    });

    // Core Selector
    this.selectCore.addEventListener('change', () => {
      const newCore = this.selectCore.value as 'snes' | 'step0';
      if (newCore === 'snes' && !this.snesReady) {
        alert('SNES Core não está disponível.');
        this.selectCore.value = this.activeCore;
        return;
      }
      if (newCore === 'step0' && !this.step0Ready) {
        alert('Demo Padrão não está disponível.');
        this.selectCore.value = this.activeCore;
        return;
      }
      this.activeCore = newCore;
      if (this.activeCore === 'step0') {
        this.valRomStatus.textContent = 'Demo Padrão Ativo';
      } else {
        this.valRomStatus.textContent = this.snesHost.isRomLoaded()
          ? 'Executando'
          : 'Aguardando ROM...';
      }
    });

    // Load Demo SNES ROM
    this.btnDemoRom.addEventListener('click', () => {
      this.loadDemoRom();
    });

    this.fileRomInput.addEventListener('change', async () => {
      const file = this.fileRomInput.files?.[0];
      if (file) {
        await this.handleRomFile(file);
        this.fileRomInput.value = '';
      }
    });

    // Drag and Drop
    window.addEventListener('dragover', (e) => {
      e.preventDefault();
      this.dropOverlay.classList.add('active');
    });

    window.addEventListener('dragleave', (e) => {
      if (e.clientX <= 0 || e.clientY <= 0 || e.clientX >= window.innerWidth || e.clientY >= window.innerHeight) {
        this.dropOverlay.classList.remove('active');
      }
    });

    window.addEventListener('drop', async (e) => {
      e.preventDefault();
      this.dropOverlay.classList.remove('active');
      const file = e.dataTransfer?.files?.[0];
      if (file) {
        await this.handleRomFile(file);
      }
    });

    // Fullscreen
    this.btnFullscreen.addEventListener('click', () => {
      if (!document.fullscreenElement) {
        this.canvasContainer.requestFullscreen().catch((err) => console.error(err));
      } else {
        document.exitFullscreen().catch((err) => console.error(err));
      }
    });

    // Salva SRAM ao sair/ocultar página
    window.addEventListener('pagehide', () => this.saveSramToStorage());
    window.addEventListener('beforeunload', () => this.saveSramToStorage());
  }

  private saveSramToStorage(): void {
    if (!this.currentRomKey || !this.snesHost.isRomLoaded()) return;
    const sram = this.snesHost.getSramView();
    if (!sram || sram.length === 0) return;

    let hasData = false;
    for (let i = 0; i < sram.length; i++) {
      if (sram[i] !== 0) {
        hasData = true;
        break;
      }
    }
    if (!hasData) return;

    try {
      let binary = '';
      const chunk = 0x8000;
      for (let i = 0; i < sram.length; i += chunk) {
        binary += String.fromCharCode(...sram.subarray(i, i + chunk));
      }
      localStorage.setItem(this.currentRomKey, btoa(binary));
    } catch {
      // Ignora erros de quota do localStorage
    }
  }

  private loadSramFromStorage(romKey: string): void {
    this.currentRomKey = romKey;
    try {
      const encoded = localStorage.getItem(romKey);
      if (!encoded) return;
      const binary = atob(encoded);
      const bytes = new Uint8Array(binary.length);
      for (let i = 0; i < binary.length; i++) {
        bytes[i] = binary.charCodeAt(i);
      }
      this.snesHost.loadSram(bytes);
    } catch {
      // Ignora dados inválidos no localStorage
    }
  }

  private setPaused(paused: boolean): void {
    this.isPaused = paused;
    this.btnPause.textContent = paused ? '▶ Continuar' : '⏸ Pausar';
    if (!paused) {
      this.lastTime = performance.now();
      this.accumulatorMs = 0;
    }
  }

  public loadDemoRom(): void {
    if (!this.snesReady) {
      alert('SNES Core não está pronto.');
      return;
    }

    try {
      const demoBytes = createSnesDemoRom();
      this.snesHost.loadRom(demoBytes);
      this.currentRomKey = null;
      this.activeCore = 'snes';
      this.selectCore.value = 'snes';
      this.setPaused(false);
      this.accumulatorMs = 0;
      this.valRomStatus.textContent = 'Demo SNES 60 FPS';
    } catch (err) {
      console.error('[App] Erro ao carregar Demo ROM:', err);
      alert(`Erro ao iniciar demo: ${err}`);
    }
  }

  private async handleRomFile(file: File): Promise<void> {
    if (!this.snesReady) {
      alert('SNES Core não está pronto. Recarregue a página.');
      return;
    }

    try {
      this.valRomStatus.textContent = `Carregando ${file.name}...`;
      const arrayBuffer = await file.arrayBuffer();
      let romBytes: Uint8Array = new Uint8Array(arrayBuffer);
      let displayName = file.name;

      if (file.name.toLowerCase().endsWith('.zip')) {
        const unzipped = fflate.unzipSync(new Uint8Array(arrayBuffer));
        let bestName: string | null = null;
        let bestData: Uint8Array | null = null;
        let bestScore = -1;

        for (const [filename, data] of Object.entries(unzipped)) {
          if (filename.endsWith('/') || filename.includes('__MACOSX') || filename.startsWith('.')) {
            continue;
          }
          const lower = filename.toLowerCase();
          let score = 1;
          if (lower.endsWith('.sfc')) score = 5;
          else if (lower.endsWith('.smc')) score = 4;
          else if (lower.endsWith('.fig') || lower.endsWith('.swc')) score = 3;
          else if (lower.endsWith('.bin') || lower.endsWith('.rom')) score = 2;

          if (data.length <= 512) continue;

          if (score > bestScore || (score === bestScore && data.length > (bestData?.length ?? 0))) {
            bestScore = score;
            bestName = filename;
            bestData = data;
          }
        }

        if (!bestData || !bestName) {
          throw new Error('Nenhuma ROM válida (.sfc / .smc / .bin / .fig / .swc) encontrada no ZIP.');
        }

        romBytes = bestData;
        displayName = bestName;
      }

      const info = this.snesHost.loadRom(romBytes);
      this.loadSramFromStorage(`snes_sram_${displayName}_${info.sizeBytes}`);
      this.activeCore = 'snes';
      this.selectCore.value = 'snes';
      this.setPaused(false);
      this.accumulatorMs = 0;
      this.valRomStatus.textContent = `${displayName} (${info.romType})`;
    } catch (err) {
      console.error('[App] Erro ao carregar ROM:', err);
      this.valRomStatus.textContent = 'Erro ao carregar ROM';
      alert(`Erro ao abrir ROM:\n${err}`);
    }
  }

  private stepEmulation(): void {
    const inputMask = this.inputManager.getButtonMask(0);
    let audioView: Float32Array;

    if (this.activeCore === 'snes' && this.snesReady) {
      this.snesHost.setInput(0, inputMask);
      this.snesHost.stepFrame();
      audioView = this.snesHost.getAudioSamplesView();
    } else if (this.step0Ready) {
      this.step0Host.setInput(0, inputMask);
      this.step0Host.stepFrame();
      audioView = this.step0Host.getAudioSamplesView();
    } else {
      return;
    }

    if (audioView.length > 0) {
      try {
        this.audioController.pushSamples(audioView);
        if (this.activeCore === 'snes') {
          this.snesHost.consumeAudioSamples(audioView.length / 2);
        } else {
          this.step0Host.consumeAudioSamples(audioView.length / 2);
        }
      } catch {
        // Ignora se áudio ainda não foi inicializado
      }
    }
  }

  private loop(now: number): void {
    if (this.isPaused) {
      this.lastTime = now;
      this.fpsBadge.textContent = 'PAUSADO';
      requestAnimationFrame((t) => this.loop(t));
      return;
    }

    const deltaMs = Math.min(now - this.lastTime, FRAME_DURATION_MS * 4);
    this.lastTime = now;
    this.accumulatorMs += deltaMs;

    let stepped = false;
    while (this.accumulatorMs >= FRAME_DURATION_MS) {
      this.stepEmulation();
      this.accumulatorMs -= FRAME_DURATION_MS;
      this.frameCount++;
      stepped = true;
    }

    if (stepped && this.renderer) {
      const pixelView =
        this.activeCore === 'snes' && this.snesReady
          ? this.snesHost.getFramebufferView()
          : this.step0Ready
            ? this.step0Host.getFramebufferView()
            : new Uint8Array(256 * 224 * 4);
      this.renderer.renderFrame(pixelView, now / 1000.0);
    }

    if (now - this.fpsUpdateTimer >= 500) {
      const elapsed = now - this.fpsUpdateTimer;
      this.currentFps = (this.frameCount * 1000) / elapsed;
      this.frameCount = 0;
      this.fpsUpdateTimer = now;
      this.fpsBadge.textContent = `${this.currentFps.toFixed(1)} FPS`;
      this.valInputDevice.textContent = this.inputManager.getGamepadStatus();
    }

    if (now - this.lastSramSaveTime >= 3000) {
      this.lastSramSaveTime = now;
      this.saveSramToStorage();
    }

    requestAnimationFrame((t) => this.loop(t));
  }
}

window.addEventListener('DOMContentLoaded', () => {
  const app = new EmulatorApplication();
  app.start();
});
