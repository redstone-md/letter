import {
  Color,
  DataTexture,
  DirectionalLight,
  type Material,
  Mesh,
  NoToneMapping,
  PCFShadowMap,
  Scene,
  type Texture,
  WebGLRenderer,
} from "three";
import type { SceneAssets } from "./assets";
import { Floor } from "./heap/floor";
import { HeapMesh } from "./heap/mesh";
import { HeroLetter } from "./letter/hero-letter";
import { type Path, tracePaths } from "./letter/path";
import { Ribbon, type RibbonLook } from "./letter/ribbon";
import { PULL, smooth } from "./letter/timeline";
import type { Room } from "./paper/material";
import { type Look, Rig } from "./rig";
import { THEMES, type Theme } from "./theme";
import { SCREENS, WINDOW } from "./window/measures";
import { ProgramWindow } from "./window/program-window";

export interface Moment {
  progress: number;
  /** The one fall of letters at the start, 0 to 1. */
  fall: number;
  /** Swing of the ribbons. */
  sway: number;
  look: Look;
}

/** Everything on the stage. It draws only when `draw` is called; nothing here runs by itself. */
export class World {
  private readonly renderer: WebGLRenderer;
  private readonly scene = new Scene();
  readonly rig: Rig;
  private readonly sun = new DirectionalLight();
  private readonly room: Room = { ambient: { value: new Color() }, open: { value: new Color() } };
  private readonly shade = { value: new Color() };
  private readonly glow = { value: 0 };
  private readonly paths: Path[] = tracePaths();
  private readonly heap: HeapMesh;
  private readonly letters: HeroLetter[];
  private readonly ribbons: Ribbon[];
  private readonly window: ProgramWindow;
  private readonly textures: Texture[];
  private readonly picture: { value: Texture };
  private last = "";

  constructor(
    canvas: HTMLCanvasElement,
    private readonly assets: SceneAssets,
    private readonly small: boolean,
  ) {
    const { textures, heap } = assets;
    this.renderer = new WebGLRenderer({ canvas, alpha: true, antialias: true, powerPreference: "high-performance" });
    this.renderer.toneMapping = NoToneMapping;
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = PCFShadowMap;
    this.renderer.shadowMap.autoUpdate = false;
    this.rig = new Rig(small);
    const blank = new DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1);
    blank.needsUpdate = true;
    this.textures = [...Object.values(textures), blank];

    const screen = SCREENS[small ? "phone" : "desk"];
    const { left, top, right, bottom } = screen.slab;
    this.picture = { value: textures.screen };
    const { picture } = this;
    const frame: RibbonLook["frame"] = { value: [left, top, right - left, bottom - top] };
    const print = { letter: textures.heroes, blank, grain: textures.grain };
    const ribbon: RibbonLook = { screen: picture, frame, grain: { value: textures.grain }, glow: this.glow };
    this.heap = new HeapMesh(heap, textures, this.room);
    this.letters = this.paths.map((path) => new HeroLetter(path, print, this.room));
    this.ribbons = this.paths.map((path) => new Ribbon(path, ribbon));
    this.window = new ProgramWindow(screen, picture, frame);
    this.scene.add(new Floor(textures.floor, this.shade), this.heap, ...this.letters, ...this.ribbons, this.window);
    this.shine();
  }

  /** Translates the shaders and hands over the pictures before the first frame, so that it does not stutter. */
  async prepare(): Promise<void> {
    this.rig.update(0, { x: 0, y: 0 });
    for (const texture of this.textures) this.renderer.initTexture(texture);
    await this.renderer.compileAsync(this.scene, this.rig.camera);
  }

  private shine(): void {
    const { sun } = this;
    sun.position.set(-7.5, 17, 13);
    sun.target.position.set(1.2, 4, 0);
    sun.castShadow = true;
    sun.shadow.mapSize.setScalar(this.small ? 1024 : 2048);
    Object.assign(sun.shadow.camera, { left: -11, right: 11, top: 9.5, bottom: -9, near: 3, far: 40 });
    sun.shadow.bias = -0.0006;
    sun.shadow.normalBias = 0.02;
    sun.shadow.intensity = 0.74;
    sun.shadow.radius = 3.2;
    this.scene.add(sun, sun.target);
  }

  set theme(theme: Theme) {
    const look = THEMES[theme];
    this.room.ambient.value.set(look.ambient).multiplyScalar(look.power);
    this.room.open.value.set(look.open).multiplyScalar(look.power);
    this.sun.color.set(look.sun);
    this.sun.intensity = look.sunPower;
    this.shade.value.set(look.shade);
    this.glow.value = look.glow;
    this.window.slab.color.set(look.slab);
    this.window.edge.color.set(look.sheet);
  }

  /** Changes the look of the program on the window. */
  set screen(screen: Texture) {
    this.textures.splice(this.textures.indexOf(this.picture.value), 1, screen);
    this.picture.value.dispose();
    this.picture.value = screen;
  }

  resize(width: number, height: number, ratio: number): void {
    this.renderer.setPixelRatio(ratio);
    this.renderer.setSize(width, height, false);
    this.rig.resize(width, height);
  }

  draw({ progress, fall, sway, look }: Moment): void {
    const { heap } = this.assets;
    // When only the view changes, the shadows of the last picture are still right.
    const moment = `${progress} ${fall} ${sway}`;
    if (moment !== this.last) {
      this.last = moment;
      this.heap.play(heap.fall, progress < PULL.from ? fall : 1, "end");
      this.heap.play(heap.pull, (progress - PULL.from) / (PULL.to + 0.02 - PULL.from), "start");
      for (const letter of this.letters) letter.update(progress, sway);
      for (const ribbon of this.ribbons) ribbon.update(progress, sway);
      this.placeWindow(progress);
      this.renderer.shadowMap.needsUpdate = true;
    }
    this.rig.update(progress, look);
    this.renderer.render(this.scene, this.rig.camera);
  }

  /** It comes from above; on a phone the words stand there, so it comes from the side. */
  private placeWindow(progress: number): void {
    const away = 8 * (1 - smooth(-0.04, 0.33, progress));
    this.window.position.copy(WINDOW.origin);
    this.window.position[this.small ? "x" : "y"] += away;
    this.window.visible = away < 7.9;
    this.window.rows = this.paths.map((path) => path.docked(progress));
  }

  /** What one picture costs. */
  get cost() {
    const { render, memory } = this.renderer.info;
    return { calls: render.calls, triangles: render.triangles, textures: memory.textures };
  }

  dispose(): void {
    this.scene.traverse((part) => {
      if (!(part instanceof Mesh)) return;
      part.geometry.dispose();
      for (const material of [part.material].flat() as Material[]) material.dispose();
    });
    for (const texture of this.textures) texture.dispose();
    this.sun.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }
}
