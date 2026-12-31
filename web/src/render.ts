import { buildAtlas, CELL, COLS, index } from './sprites';
import type { Engine } from './engine';

const QUAD = `#version 300 es
in vec2 p; void main(){ gl_Position=vec4(p,0.,1.); }`;

const TERRAIN = `#version 300 es
precision highp float; precision highp int;
uniform sampler2D A,B; uniform vec2 cam,res; uniform float scale,time,year; uniform int layer; uniform ivec2 size; out vec4 o;
float h2(vec2 p){ p=fract(p*vec2(.1031,.1030)); p+=dot(p,p.yx+33.33); return fract((p.x+p.y)*p.x*3.7); }
float vn(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(h2(i),h2(i+vec2(1,0)),f.x),mix(h2(i+vec2(0,1)),h2(i+1.),f.x),f.y); }
float fb(vec2 p){ return vn(p)*.55+vn(p*2.1+7.)*.3+vn(p*4.3+3.)*.15; }
ivec2 cl(ivec2 t){ return clamp(t,ivec2(0),size-1); }
vec4 a(ivec2 t){ return texelFetch(A,cl(t),0)*255.; }
vec4 b(ivec2 t){ return texelFetch(B,cl(t),0)*255.; }
bool sea(float k){ return k<1.5||k>16.5; } bool wet(float k){ return k<3.5||k>16.5; }
vec3 hue(float c){ float h=(c-1.)/250.*6.; vec3 k=clamp(abs(mod(h+vec3(0,4,2),6.)-3.)-1.,0.,1.); return mix(vec3(.47),k,.62)*vec3(.95,.88,1.); }
float height(vec2 p){ vec2 q=p-.5; ivec2 i=ivec2(floor(q)); vec2 f=fract(q); f=f*f*(3.-2.*f); return mix(mix(a(i).g,a(i+ivec2(1,0)).g,f.x),mix(a(i+ivec2(0,1)).g,a(i+1).g,f.x),f.y); }
float soilAt(vec2 p){ vec2 q=p-.5; ivec2 i=ivec2(floor(q)); vec2 f=fract(q); f=f*f*(3.-2.*f); return mix(mix(b(i).b,b(i+ivec2(1,0)).b,f.x),mix(b(i+ivec2(0,1)).b,b(i+1).b,f.x),f.y)/200.; }
float seg(vec2 p,vec2 q){ return length(p-q*clamp(dot(p,q)/dot(q,q),0.,1.)); }
vec3 ground(float k,vec2 p,float soil,float n){
  if(k<4.5&&k>3.5) return mix(vec3(.86,.78,.55),vec3(.80,.70,.46),n);
  if(k<5.5||k<3.5) return mix(vec3(.52,.68,.33),vec3(.41,.60,.29),clamp(n*.7+soil*.35,0.,1.));
  if(k<6.5) return mix(vec3(.75,.71,.40),vec3(.64,.63,.34),n);
  if(k<7.5) return mix(vec3(.90,.74,.47),vec3(.83,.64,.38),n);
  if(k<8.5) return mix(vec3(.30,.49,.26),vec3(.24,.42,.24),n);
  if(k<9.5) return mix(vec3(.31,.46,.35),vec3(.24,.39,.31),n);
  if(k<10.5) return mix(vec3(.66,.66,.52),vec3(.55,.58,.45),n);
  if(k<11.5) return mix(vec3(.95,.97,.98),vec3(.85,.90,.94),n);
  if(k<12.5) return mix(vec3(.62,.60,.43),vec3(.52,.50,.37),n);
  if(k<13.5) return mix(vec3(.55,.53,.55),vec3(.45,.43,.47),n);
  if(k<14.5) return mix(vec3(.20,.45,.24),vec3(.13,.36,.22),n);
  if(k<15.5) return mix(vec3(.80,.72,.38),vec3(.66,.66,.32),clamp(n*.6+soil*.4,0.,1.));
  return mix(vec3(.36,.52,.38),vec3(.27,.45,.42),smoothstep(.4,.6,n));
}
void main(){
  vec2 P=(vec2(gl_FragCoord.x,res.y-gl_FragCoord.y)-res*.5)/scale+cam;
  vec2 warp=(vec2(vn(P*1.7),vn(P*1.7+51.))-.5)*.75+(vec2(vn(P*5.),vn(P*5.+9.))-.5)*.22;
  vec2 W=P+warp; ivec2 t=ivec2(floor(W)); vec4 T=a(t); vec4 L=b(t); float k=T.r;
  // smooth height
  float e=height(P); vec2 grad=vec2(height(P+vec2(1.1,0))-height(P-vec2(1.1,0)),height(P+vec2(0,1.1))-height(P-vec2(0,1.1)))*.5;
  float n=fb(P*.55); vec3 c; float lat=abs(P.y/float(size.y)-.5)*2.;
  float cold=smoothstep(.25,.0,abs(year-.875))*1.; // winter depth
  vec3 deep=vec3(.07,.27,.38), mid=vec3(.13,.43,.52), pale=vec3(.36,.68,.68);
  float rip=vn(P*2.3+vec2(time*.25,time*.13))*.5+vn(P*3.1-vec2(time*.17,0.))*.5;
  vec3 water=mix(deep,mid,smoothstep(40.,88.,e)); water=mix(water,pale,smoothstep(86.,101.,e)*.85); water+=(rip-.5)*.045;
  if(sea(k)){
    c=water; float shore=0.; if(k>16.5){ float crack=smoothstep(.035,.0,abs(vn(W*.45)-.5)); c=mix(vec3(.90,.95,.97),vec3(.78,.88,.93),n); c=mix(c,mid,crack*.55); }
    for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){ if(!sea(a(t+ivec2(x,y)).r)){ vec2 m=vec2(t)+vec2(x,y)+.5; vec2 d=max(abs(W-m)-.5,0.); shore=max(shore,1.-length(d)); } }
    float band=shore+.10*sin(time*.9+n*20.); c=mix(c,vec3(.88,.96,.93),smoothstep(.72,.93,band)*.65);
  } else {
    float g=k; if(k>2.5&&k<3.5){ g=5.; for(int i=0;i<4;i++){ ivec2 d=ivec2(i==0?1:i==1?-1:0,i==2?1:i==3?-1:0); float v=a(t+d).r; if(!wet(v)){ g=v; break; } } }
    float soil=soilAt(P);
    c=ground(g,P,soil,n);
    bool woods=(g>7.5&&g<9.5)||(g>13.5&&g<14.5);
    if(woods){ // canopy texture stands in for tree sprites from afar
      float tr=T.b/255.; c=mix(ground(5.,P,soil,n)*.96,c,smoothstep(.05,.35,tr));
      vec2 cp=P*2.2; vec2 ci=floor(cp); vec2 cf=fract(cp)-.5+(vec2(h2(ci),h2(ci+9.))-.5)*.5; float can=smoothstep(.46,.30,length(cf))*step(h2(ci+3.),tr*1.5+.1);
      float far=1.-smoothstep(9.,14.,scale); c=mix(c,mix(vec3(.17,.35,.20),vec3(.27,.47,.25),h2(ci+5.)),can*far*.8);
    }
    c*=1.+clamp((-grad.x-grad.y)*.012,-.20,.20);
    float autumn=smoothstep(.12,.0,abs(year-.66)); if(g>4.5&&g<8.5&&g!=7.&&lat>.3) c=mix(c,c*vec3(1.17,.98,.72),autumn*.55);
    float snow=smoothstep(.0,.18,cold*.9+lat*.75+(e-150.)*.004+(n-.5)*.35-1.02); if(g!=7.) c=mix(c,vec3(.93,.95,.98),snow*.82);
    // lakes and rivers
    if(k>1.5&&k<2.5){ c=mix(mid,pale,.45)+(rip-.5)*.05; }
    vec2 cc=W-(vec2(t)+.5); float rd=9.,wd=9.,lvl=0.;
    vec4 nb[8]; for(int i=0;i<8;i++){ ivec2 d=ivec2(i==0||i==4||i==5?1:i==1||i==6||i==7?-1:0,i==2||i==4||i==6?1:i==3||i==5||i==7?-1:0); nb[i]=a(t+d); }
    if(k>2.5&&k<3.5){ rd=length(cc)-.05; for(int i=0;i<4;i++) if(wet(nb[i].r)){ vec2 d=vec2(i==0?1:i==1?-1:0,i==2?1:i==3?-1:0); rd=min(rd,seg(cc,d)); }
      c=mix(c,vec3(.80,.76,.55),smoothstep(.40,.33,rd)*.7); c=mix(c,mix(mid,pale,.35)+(rip-.5)*.06,smoothstep(.33,.28,rd)); }
    // roads
    vec2 cp=P+warp*.35-(vec2(ivec2(floor(P+warp*.35)))+.5); ivec2 rt=ivec2(floor(P+warp*.35)); float self=a(rt).a;
    for(int i=0;i<8;i++){ ivec2 d=ivec2(i==0||i==4||i==5?1:i==1||i==6||i==7?-1:0,i==2||i==4||i==6?1:i==3||i==5||i==7?-1:0); float v=a(rt+d).a;
      if(self>140.&&v>140.){ if(i>3){ if(a(rt+ivec2(d.x,0)).a>140.||a(rt+ivec2(0,d.y)).a>140.) continue; } float s=seg(cp,vec2(d)); if(s<wd){ wd=s; lvl=min(self,v); } } }
    for(int i=0;i<4;i++){ ivec2 s=ivec2(i<2?1:-1,i%2==0?1:-1); float u=a(rt+ivec2(s.x,0)).a,v=a(rt+ivec2(0,s.y)).a; if(self<140.&&u>140.&&v>140.&&a(rt+s).a<140.){ vec2 A0=vec2(s.x,0),B0=vec2(0,s.y); float d=seg(cp-A0,B0-A0); if(d<wd){ wd=d; lvl=min(u,v);} } }
    float rw=lvl>200.?.17:.10; float road=smoothstep(rw+.05,rw-.02,wd);
    if(k<2.5) road=0.;
    c=mix(c,lvl>200.?vec3(.80,.72,.58):vec3(.70,.60,.42),road*(lvl>200.?.95:.75));
    if(self<140.) c=mix(c,vec3(.66,.58,.38),clamp(self/140.,0.,1.)*.22*step(3.5,k));
    if(L.a>8.) c=mix(c,vec3(.85,.62,.33),L.a/255.*.42*(.75+.5*vn(P*3.)));
  }
  if(layer==1&&!sea(k)){ float s=L.b/200.; vec3 r=s<.5?mix(vec3(.55,.22,.20),vec3(.93,.80,.42),s*2.):mix(vec3(.93,.80,.42),vec3(.20,.52,.28),min(s*2.-1.,1.)); c=mix(c,r,.82); }
  if(layer==3){ float s=L.b/200.; vec3 r=s<.25?mix(vec3(.86,.93,1.),vec3(.45,.68,.90),s*4.):s<.55?mix(vec3(.45,.68,.90),vec3(.55,.78,.45),(s-.25)/.3):s<.8?mix(vec3(.55,.78,.45),vec3(.97,.80,.35),(s-.55)/.25):mix(vec3(.97,.80,.35),vec3(.82,.25,.18),min((s-.8)*4.,1.)); c=mix(c,r,sea(k)?0.:.72); }
  if(layer>=4&&!sea(k)) c=mix(c,vec3(dot(c,vec3(.33)))*vec3(.98,.95,1.),.72);
  if(layer==4&&!sea(k)&&L.b>.5){ float g=L.b; vec3 r=g<4.5?vec3(.62,.26,.20):g<6.5?vec3(.80,.50,.30):g<7.5?vec3(.25,.75,.62):g<8.5?vec3(.80,.86,.92):g<9.5?vec3(1.):vec3(1.,.80,.20); c=mix(c,r,scale>14.?.35:.9); }
  // territory: soft wash plus a line just inside the border
  vec2 V=P+(vec2(vn(P*.9),vn(P*.9+51.))-.5)*.8; ivec2 bt=ivec2(floor(V)); L=b(bt);
  float me=L.g, own=L.r; bool land=layer==2;
  if(own>.5){
    float edge=9.; for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){ if(x==0&&y==0) continue; vec4 v=b(bt+ivec2(x,y)); if(me>.5?v.g!=me:v.r!=own){ vec2 m=vec2(bt)+vec2(x,y)+.5; edge=min(edge,length(max(abs(V-m)-.5,0.))); } }
    vec3 col=me>.5?hue(me):vec3(.96,.94,.88); float px=1./scale; float wdt=max(.10,1.6*px);
    float wash=sea(k)?.10:(sea(k)?0.:me>.5?.13:.03); if(land) wash=me>.5?.72:.25; c=mix(c,col,wash);
    if(layer>=5&&!sea(k)&&L.b>.5){ float s=L.b/200.; vec3 r=layer==7||layer==8?hue(L.b):layer==9?(L.b>250.?vec3(1.,.31,.63):s<.5?mix(vec3(.15,.25,.18),vec3(.85,.76,.29),s*2.):mix(vec3(.85,.76,.29),vec3(.71,.27,.18),min(s*2.-1.,1.))):layer==5?(s<.5?mix(vec3(.30,.12,.16),vec3(.85,.25,.12),s*2.):mix(vec3(.85,.25,.12),vec3(1.,.93,.55),s*2.-1.)):mix(vec3(.12,.20,.38),vec3(.45,.95,.98),s); c=mix(c,r,.85); }
    if(me>.5){ c=mix(c,col*.72,smoothstep(wdt*3.4,wdt,edge)*.45); c=mix(c,col*.62+.06,smoothstep(wdt+px,wdt-px*.5,edge)*.95); }
    else c=mix(c,vec3(.98),smoothstep(wdt+px,wdt-px*.5,edge)*.55*step(.45,fract((P.x+P.y)*1.6)));
  } else if(land&&!sea(k)) c=mix(c,vec3(dot(c,vec3(.33)))*1.1,.6);
  vec2 out2=max(max(-P,P-vec2(size)),0.); c=mix(c,vec3(.07,.27,.38),clamp(max(out2.x,out2.y)*2.,0.,1.));
  o=vec4(c,1.);
}`;

const SPRITE_V = `#version 300 es
in vec2 p; in vec4 i0; in vec4 i1; in float i2; uniform vec2 cam,res; uniform float scale; uniform vec2 grid; out vec2 uv; out vec4 tint;
void main(){ // i0: x,y (foot), width, height; i1: cell, rgb; i2: alpha
  vec2 w=i0.xy+vec2((p.x-.5)*i0.z,(p.y-1.)*i0.w); vec2 s=((w-cam)*scale)/res*2.; gl_Position=vec4(s.x,-s.y,0.,1.);
  float c=abs(i1.x)-1.; vec2 cell=vec2(mod(c,grid.x),floor(c/grid.x)); vec2 u=p; if(i1.x<0.) u.x=1.-u.x;
  uv=(cell+(u*.90625+.046875))/grid; tint=vec4(i1.yzw,i2); }`;
const SPRITE_F = `#version 300 es
precision highp float; in vec2 uv; in vec4 tint; uniform sampler2D S; out vec4 o;
void main(){ vec4 c=texture(S,uv); // premultiplied; magenta carries the flag colour
  float m=max(min(c.r,c.b)-c.g,0.); c.rgb=c.rgb-m*vec3(1.,0.,1.)+m*tint.rgb; o=c*tint.a; }`;
const DOT_V = `#version 300 es
in vec4 i0; in vec4 i1; uniform vec2 cam,res; uniform float scale; out vec3 col;
void main(){ vec2 s=((i0.xy-cam)*scale)/res*2.; gl_Position=vec4(s.x,-s.y,0.,1.); gl_PointSize=i0.z; col=i1.yzw; }`;
const DOT_F = `#version 300 es
precision highp float; in vec3 col; out vec4 o; void main(){ float d=length(gl_PointCoord-.5); if(d>.5) discard; float a=smoothstep(.5,.4,d); o=vec4(mix(vec3(.12,.07,.13),col,smoothstep(.42,.30,d))*a,a); }`;

function program(gl: WebGL2RenderingContext, v: string, f: string) {
  const p = gl.createProgram()!;
  for (const [type, src] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]] as const) {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error('Shader: ' + gl.getShaderInfoLog(s));
    gl.attachShader(p, s);
  }
  ['p', 'i0', 'i1', 'i2'].forEach((n, i) => gl.bindAttribLocation(p, i, n));
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error('Shader: ' + gl.getProgramInfoLog(p));
  const u: Record<string, WebGLUniformLocation> = {};
  for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i)!.name; u[n] = gl.getUniformLocation(p, n)!; }
  return { p, u };
}

export type RGB = [number, number, number];
/** Must match hue() in the terrain shader. */
export function flag(h: number): RGB {
  if (h < 0) return [0.72, 0.68, 0.62];
  const s = Math.floor(h / 360 * 250) / 250 * 6;
  const k = [0, 4, 2].map(o => Math.min(1, Math.max(0, Math.abs(((s + o) % 6) - 3) - 1)));
  const m = [0.95, 0.88, 1];
  return k.map((v, i) => (0.47 + (v - 0.47) * 0.62) * m[i]) as RGB;
}
export const css = (c: RGB, k = 1) => '#' + c.map(v => Math.round(Math.min(1, v * k) * 255).toString(16).padStart(2, '0')).join('');

export interface Camera { x: number; y: number; scale: number }
const STRIDE = 9;
const noise = (i: number, k: number) => { const v = Math.sin(i * 12.9898 + k * 78.233) * 43758.5453; return v - Math.floor(v); };

/** Map layer to what the simulation should put in the spare tile channel. */
const SHOW = [0, 0, 0, 1, 4, 2, 3, 5, 6, 7];
/** Tints for what lies in the ground, by good. */
export const ORE: Record<number, RGB> = { 3: [0.62, 0.26, 0.20], 6: [0.80, 0.50, 0.30], 7: [0.25, 0.75, 0.62], 8: [0.80, 0.86, 0.92], 9: [1, 1, 1], 10: [1, 0.80, 0.20] };

export class Renderer {
  cam: Camera = { x: 120, y: 80, scale: 6 };
  layer = 0;
  w = 0; h = 0;
  private gl: WebGL2RenderingContext;
  private terrain; private sprites; private dots;
  private texA; private texB; private atlas!: WebGLTexture;
  private quad; private inst; private vaoQuad; private vaoSprite; private vaoDot;
  private grid = [COLS, 1];
  private tilesA = new Uint8Array(); private tilesB = new Uint8Array(); private data = new Float32Array(STRIDE * 40000); private n = 0;
  private spare = new Float32Array(); private keys = new Uint16Array(40000); private row = 0;
  private flags = new Map<number, RGB>();
  constructor(public canvas: HTMLCanvasElement) {
    const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('Ta przeglądarka nie obsługuje WebGL2, potrzebnego do rysowania mapy.');
    this.gl = gl;
    this.terrain = program(gl, QUAD, TERRAIN);
    this.sprites = program(gl, SPRITE_V, SPRITE_F);
    this.dots = program(gl, DOT_V, DOT_F);
    this.texA = gl.createTexture()!; this.texB = gl.createTexture()!;
    this.quad = gl.createBuffer()!; this.inst = gl.createBuffer()!;
    this.vaoQuad = gl.createVertexArray()!; this.vaoSprite = gl.createVertexArray()!; this.vaoDot = gl.createVertexArray()!;
    const unit = gl.createBuffer()!;
    gl.bindVertexArray(this.vaoQuad);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.quad);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(this.vaoSprite);
    gl.bindBuffer(gl.ARRAY_BUFFER, unit);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    for (const [vao, div] of [[this.vaoSprite, 1], [this.vaoDot, 0]] as const) {
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.inst);
      [[1, 4, 0], [2, 4, 16], [3, 1, 32]].forEach(([loc, size, off]) => { gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, size, gl.FLOAT, false, STRIDE * 4, off); gl.vertexAttribDivisor(loc, div); });
    }
    gl.bindVertexArray(null);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  }
  async init() {
    const gl = this.gl, c = await buildAtlas();
    this.grid = [COLS, c.height / CELL];
    this.atlas = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.atlas);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, c);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 4);
  }
  setTiles(e: Engine, w: number, h: number) {
    const gl = this.gl;
    this.w = w; this.h = h;
    const [a, b] = e.tiles(SHOW[this.layer]);
    this.tilesA = a.slice(); this.tilesB = b.slice();
    for (const [t, d] of [[this.texA, a], [this.texB, b]] as const) {
      gl.bindTexture(gl.TEXTURE_2D, t);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, d);
      for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST);
      for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
    }
  }
  resize() {
    const d = Math.min(devicePixelRatio || 1, 2), w = Math.round(this.canvas.clientWidth * d), h = Math.round(this.canvas.clientHeight * d);
    if (this.canvas.width !== w || this.canvas.height !== h) { this.canvas.width = w; this.canvas.height = h; }
    return d;
  }
  /** Screen pixels to tile coordinates, and back. */
  toWorld(sx: number, sy: number) { const c = this.canvas; return { x: (sx - c.clientWidth / 2) / this.cam.scale + this.cam.x, y: (sy - c.clientHeight / 2) / this.cam.scale + this.cam.y }; }
  toScreen(x: number, y: number) { const c = this.canvas; return { x: (x - this.cam.x) * this.cam.scale + c.clientWidth / 2, y: (y - this.cam.y) * this.cam.scale + c.clientHeight / 2 }; }

  private color(h: number) { let c = this.flags.get(h); if (!c) this.flags.set(h, c = flag(h)); return c; }
  private push(x: number, y: number, w: number, h: number, cell: number, c: RGB, alpha = 1, flip = false) {
    if ((this.n + 1) * STRIDE > this.data.length) { const d = new Float32Array(this.data.length * 2); d.set(this.data); this.data = d; const k = new Uint16Array(this.keys.length * 2); k.set(this.keys); this.keys = k; }
    this.data.set([x, y, w, h, flip ? -(cell + 1) : cell + 1, c[0], c[1], c[2], alpha], this.n * STRIDE);
    this.keys[this.n++] = this.row;
  }
  /** Stable counting sort by row, so nearer things cover farther ones. */
  private sort(rows: number) {
    const { n, keys, data } = this, start = new Uint32Array(rows + 1);
    for (let i = 0; i < n; i++) start[keys[i] + 1]++;
    for (let r = 0; r < rows; r++) start[r + 1] += start[r];
    if (this.spare.length < data.length) this.spare = new Float32Array(data.length);
    for (let i = 0; i < n; i++) { const from = i * STRIDE; this.spare.set(data.subarray(from, from + STRIDE), start[keys[i]]++ * STRIDE); }
    [this.data, this.spare] = [this.spare, data];
  }

  draw(e: Engine, blend: number, time: number, yearPart: number, picked: number | null) {
    const gl = this.gl, dpr = this.resize(), { cam } = this;
    const W = this.canvas.width, H = this.canvas.height, scale = cam.scale * dpr;
    gl.viewport(0, 0, W, H);
    const common = (p: { p: WebGLProgram; u: Record<string, WebGLUniformLocation> }) => { gl.useProgram(p.p); gl.uniform2f(p.u.cam, cam.x, cam.y); gl.uniform2f(p.u.res, W, H); gl.uniform1f(p.u.scale, scale); };
    gl.disable(gl.BLEND);
    common(this.terrain);
    const u = this.terrain.u;
    gl.uniform1f(u.time, time); gl.uniform1f(u.year, yearPart); gl.uniform1i(u.layer, this.layer); gl.uniform2i(u.size, this.w, this.h);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.texA); gl.uniform1i(u.A, 0);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, this.texB); gl.uniform1i(u.B, 1);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindVertexArray(this.vaoQuad);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    const px = cam.scale; // CSS pixels per tile
    const x0 = Math.floor(cam.x - W / 2 / scale) - 2, x1 = Math.ceil(cam.x + W / 2 / scale) + 2;
    const y0 = Math.floor(cam.y - H / 2 / scale) - 2, y1 = Math.ceil(cam.y + H / 2 / scale) + 4;
    const seen = (x: number, y: number) => x > x0 && x < x1 && y > y0 && y < y1;

    // Everything standing is drawn back to front, bucketed by map row.
    const last = Math.max(1, y1 - y0 + 1);
    const at = (y: number) => { this.row = Math.min(last, Math.max(1, Math.floor(y) - y0)); };
    const plain: RGB = [1, 1, 1];
    this.n = this.row = 0;
    const season = Math.floor(yearPart * 4);
    const blds = e.floats('buildings').slice();
    const taken = new Set<number>();
    for (let i = 0; i < blds.length; i += 8) {
      const [x, y, kind, level, progress, hue, ruin] = blds.subarray(i, i + 7);
      const big = kind === 0 || kind === 2 || kind === 3 || kind === 8 ? 2 : 1;
      for (let a = 0; a < big; a++) for (let b = 0; b < big; b++) taken.add((y + b) * this.w + x + a);
      if (!seen(x, y)) continue;
      const c = this.color(hue);
      if ((kind === 2 || kind === 3) && !ruin) {
        // Fields lie flat, beneath everything that stands.
        const cell = progress < 1 ? index.field_winter : kind === 3 ? index.pasture : index[['field_spring', 'field_summer', 'field_ripe', 'field_winter'][season]];
        this.row = 0;
        this.push(x + 1, y + 2, 2.05, 2.05, cell, plain, progress < 1 ? 0.35 + progress * 0.5 : 1);
        continue;
      }
      if (ruin && (kind === 2 || kind === 3)) continue;
      const name = ruin ? 'ruin' : progress < 1 ? 'site' : ['warehouse', 'house' + Math.min(3, level), '', '', 'mine', 'smithy', 'shrine', 'port', 'castle'][kind];
      const s = kind === 0 ? 2.5 : kind === 8 ? 2.9 : kind === 1 ? 1.45 : 1.75;
      // Far out, buildings are drawn larger than life so towns stay visible.
      const k = s * Math.max(1, Math.min(kind === 0 || kind === 8 ? 2.2 : 1.35, 9 / px));
      const cell = index[kind === 0 && level === 9 && !ruin && progress >= 1 ? 'capital' : name];
      at(y + big - 1); this.push(x + big / 2, y + big + 0.05, k, k, cell, c);
    }
    if (px > 8) {
      const fade = Math.min(1, (px - 8) / 3);
      for (let y = Math.max(0, y0); y <= Math.min(this.h - 1, y1); y++) for (let x = Math.max(0, x0); x <= Math.min(this.w - 1, x1); x++) {
        const i = y * this.w + x, b = this.tilesA[i * 4], trees = this.tilesA[i * 4 + 2];
        if (taken.has(i)) continue;
        if (this.layer === 4) {
          const ore = ORE[this.tilesB[i * 4 + 2]];
          if (ore) { at(y); this.push(x + 0.5, y + 1, 1.25, 1.25, index.ore, ore, fade); continue; }
        }
        if (b === 14) {
          if (trees < 40) continue;
          for (let k = 0; k < 2; k++) { const s = 1.35 + noise(i, k + 5) * 0.6; at(y); this.push(x + 0.2 + k * 0.5 + noise(i, k + 9) * 0.3, y + 0.5 + noise(i, k + 11) * 0.5, s, s, noise(i, k + 2) < 0.55 ? index.palm : index.oak, plain, fade, noise(i, k) > 0.5); }
        } else if (b === 15) { if (noise(i, 1) < 0.10) { const s = 1.4 + noise(i, 2) * 0.5; at(y); this.push(x + 0.5, y + 0.9, s, s, index.acacia, plain, fade, noise(i, 3) > 0.5); } }
        else if (b === 16) { if (noise(i, 1) < 0.45) { at(y); this.push(x + 0.5, y + 0.9, 1, 1, index.reed, plain, fade, noise(i, 3) > 0.5); } }
        else if (b === 8 || b === 9) {
          const many = trees > 95 ? 2 : trees > 30 ? 1 : 0;
          for (let k = 0; k < many; k++) {
            const r = noise(i, k), s = 1.15 + noise(i, k + 5) * 0.55, cell = b === 9 ? index.pine : r < 0.7 ? index.oak : r < 0.9 ? index.birch : index.pine;
            const tx = x + 0.2 + (k * 0.5) + noise(i, k + 9) * 0.35, ty = y + 0.5 + noise(i, k + 11) * 0.5;
            at(y); this.push(tx, ty, s, s, cell, plain, fade, r > 0.5);
          }
        } else if (b === 13 && noise(i, 1) < 0.62) { const s = 1.7 + noise(i, 2) * 0.9; at(y); this.push(x + 0.5, y + 1, s, s, index.peak, plain, fade); }
        else if (b === 12 && noise(i, 1) < 0.30) { const s = 1.2 + noise(i, 2) * 0.6; at(y); this.push(x + 0.5, y + 0.95, s, s * 0.95, index.hill, plain, fade); }
        else if (b === 7 && noise(i, 1) < 0.07) { at(y); this.push(x + 0.5, y + 0.9, 0.95, 0.95, index.cactus, plain, fade); }
      }
    }
    const agents = e.floats('agents', blend).slice();
    const people = px >= 9, size = Math.max(0.62, Math.min(1, 15 / px));
    const looks = ['woman', 'man', 'child', 'elder', 'soldier'];
    let ring: [number, number] | null = null;
    if (people) for (let i = 0; i < agents.length; i += 8) {
      const x = agents[i], y = agents[i + 1];
      if (!seen(x, y)) continue;
      const look = agents[i + 2], slot = agents[i + 6], marks = agents[i + 7], jx = (noise(slot, 1) - 0.5) * 0.55, jy = (noise(slot, 2) - 0.5) * 0.45;
      const cell = index[look < 3 ? looks[look] + (slot % 3) : looks[look]], c = this.color(agents[i + 3]), flip = agents[i + 5] < 0, s = look === 2 ? size * 0.85 : size;
      if (slot === picked) ring = [x + 0.5 + jx, y + 0.72 + jy];
      const cx = x + 0.5 + jx, cy = y + 0.75 + jy;
      at(y); {
        this.push(cx, cy, s, s, cell, c, 1, flip);
        if (marks & 2) this.push(cx + (flip ? -0.2 : 0.2) * s, cy - 0.06, s * 0.42, s * 0.42, index.sack, plain);
        if (px > 16 && marks & 1) this.push(cx, cy - s * 0.92, s * 0.42, s * 0.42, index.ill, plain);
        else if (px > 16 && marks & 4) this.push(cx, cy - s * 0.92, s * 0.42, s * 0.42, index.hungry, plain);
      }
    }
    const groups = e.floats('groups').slice(), clock = time * 3;
    for (let i = 0; i < groups.length; i += 7) {
      const [x, y, kind, hue, afloat] = groups.subarray(i, i + 5);
      if (!seen(x, y)) continue;
      const c = this.color(hue), k = kind % 10, big = Math.max(1, 13 / px);
      at(y + 0.5);
      if (afloat) this.push(x + 0.5, y + 0.9 + Math.sin(clock + i) * 0.04, 1.6 * big, 1.6 * big, index.boat, c);
      else {
        if (k === 2 || k === 4) this.push(x + 0.5, y + 0.95, 1.25 * big, 1.25 * big, index.cart, c);
        if (k === 0 || k === 3) this.push(x + 0.65, y + 0.5, 1.5 * big, 1.5 * big, index.banner, c);
        if (kind >= 10) this.push(x + 0.5, y - 0.5 + Math.sin(clock * 2) * 0.08, 1.5 * big, 1.5 * big, index.swords, plain);
      }
    }
    this.sort(last + 1);
    this.flush(this.sprites, common, () => {
      gl.bindTexture(gl.TEXTURE_2D, this.atlas);
      gl.uniform1i(this.sprites.u.S, 0);
      gl.uniform2f(this.sprites.u.grid, this.grid[0], this.grid[1]);
      gl.bindVertexArray(this.vaoSprite);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, this.n);
    });
    if (!people) {
      this.n = 0;
      const r = Math.max(px < 4 ? 2.2 : 3.2, Math.min(6, px * 0.8)) * dpr;
      for (let i = 0; i < agents.length; i += 8) {
        const slot = agents[i + 6];
        if (!seen(agents[i], agents[i + 1])) continue;
        if (slot === picked) ring = [agents[i] + 0.5, agents[i + 1] + 0.5];
        const c = this.color(agents[i + 3]);
        this.push(agents[i] + 0.5 + (noise(slot, 1) - 0.5) * 0.7, agents[i + 1] + 0.5 + (noise(slot, 2) - 0.5) * 0.7, r, 0, 0, [c[0] * 0.5 + 0.5, c[1] * 0.5 + 0.5, c[2] * 0.5 + 0.5]);
      }
      this.flush(this.dots, common, () => { gl.bindVertexArray(this.vaoDot); gl.drawArrays(gl.POINTS, 0, this.n); });
    }
    gl.bindVertexArray(null);
    return ring;
  }
  private flush(p: any, common: (p: any) => void, go: () => void) {
    if (!this.n) return;
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.inst);
    gl.bufferData(gl.ARRAY_BUFFER, this.data.subarray(0, this.n * STRIDE), gl.DYNAMIC_DRAW);
    common(p);
    go();
  }
}
