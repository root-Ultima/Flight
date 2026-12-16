// Experimental append-to-blob implementation for finite, small streams.
// Uses a capped, document-local buffer. No remote fetching or key handling.
(() => {
  if ('MediaSource' in window) return;
  const sources = new Map();
  const stats = window.__flightMediaStats = {created:0,attached:0,types:[],appends:0,bytes:0,flushed:0,rejected:0};
  function mediaFor(source,type) {
    if(!type.startsWith('audio/'))return source.element;
    if(!source.audio) {
      const a = source.audio = new Audio(), v=source.element;
      const sync=()=>{a.muted=v.muted;a.volume=v.volume;a.playbackRate=v.playbackRate;
        if(a.readyState>0&&Math.abs(v.currentTime-a.currentTime)>.4)a.currentTime=v.currentTime;
        if (v.paused || v.ended) a.pause();
        else if(a.paused)a.play().catch(()=>{});
      };
      for(const e of ['volumechange','playing','pause','ended','timeupdate','ratechange','seeked']) v.addEventListener(e,sync);
      a.addEventListener('canplay',sync);
      sync();
    }
    return source.audio;
  }
  const make = URL.createObjectURL.bind(URL);
  const release = URL.revokeObjectURL.bind(URL);
  const desc = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, 'src');
  const evt = (target,type) => {
    const e = new Event(type);
    target.dispatchEvent(e);
    target['on'+type]?.call(target,e);
  };
  class SourceBuffer extends EventTarget {
    constructor(source, type) {
      super();
      this.source=source;
      this.el=mediaFor(source,type);this.type=type.split(';')[0];
      this.mode='segments';
      this.chunks=[];
      this.pendingResume=false;
      this.el.addEventListener('ended',()=>{ if (this.size>this.latest) {this.pendingResume=true;this.flush()} });
      this.el.addEventListener('waiting',()=>{ if(this.size>this.latest && this.el.currentTime>0)this.flush() });
      this.size=0;
      this.timestampOffset=0;
      this.appendWindowStart=0;
      this.appendWindowEnd=Infinity;
      this.updating=false;
    }
    get buffered(){return this.el.buffered}
    appendBuffer(data) {
      stats.appends++;stats.bytes+=data.byteLength; if(this.updating) throw new DOMException('Updating', 'InvalidStateError');
      if(this.size+data.byteLength>24*1024*1024)throw new DOMException('Full','QuotaExceededError');
      const bytes = ArrayBuffer.isView(data)?new Uint8Array(data.buffer,data.byteOffset,data.byteLength):new Uint8Array(data);
      this.chunks.push(bytes.slice());
      this.size+=bytes.length;
      this.updating=true;
      setTimeout(()=>{
        evt(this,'updatestart');
        this.updating=false;
        evt(this,'update');
        evt(this,'updateend');
        clearTimeout(this.timer);
        this.timer=setTimeout(()=>this.flush(),this.latest?3500:1000);
      },0);
    }
    flush() {
      if(!this.chunks.length || this.latest===this.size)return;
      this.latest=this.size;
      stats.flushed++;const el=this.el;
      const position=el.currentTime;
      const resume=!el.paused||el.ended||this.pendingResume;
      this.pendingResume=resume;
      const generation=this.latest;
      const url=make(new Blob(this.chunks,{type:this.type}));
      desc.set.call(el,url);
      if(this.previous) release(this.previous);
      this.previous=url;
      el.addEventListener('loadedmetadata',()=>{
        if(this.latest!==generation)return;
        const restore=()=>{
          if(this.latest!==generation||!resume)return;
          el.play().then(()=>{this.pendingResume=false}).catch(()=>{});
        };
        if(position>0){
          el.addEventListener('seeked',restore,{once:true});
          el.currentTime=position;
        }
        restore();
      },{once:true});
    }
    abort(){clearTimeout(this.timer);this.updating=false;evt(this,'abort');evt(this,'updateend')}
    remove(start,end){
      if(start===0 && end>=this.source.duration){ this.chunks=[];this.size=0;this.latest=0; }
      else throw new DOMException('Partial removal unavailable','NotSupportedError');
      setTimeout(()=>evt(this,'updateend'),0);
    }
    changeType(type) {this.type=type.split(';')[0]}
  }
  class MediaSource extends EventTarget {
    constructor(){
      super();
      stats.created++;this.readyState='closed';
      this.duration=NaN;
      this.sourceBuffers=[];
      this.activeSourceBuffers=this.sourceBuffers;
    }
    static isTypeSupported(type) {
      return /^(video|audio)\/(webm|mp4)(;|$)/i.test(type) &&
        !!document.createElement('video').canPlayType(type);
    }
    addSourceBuffer(type){
      if(stats.types.length<8)stats.types.push(type);
      if(this.sourceBuffers.length>=2 || !MediaSource.isTypeSupported(type)){stats.rejected++;throw new DOMException('Unsupported stream','NotSupportedError');}
      const b=new SourceBuffer(this,type);
      this.sourceBuffers.push(b);
      return b;
    }
    removeSourceBuffer(b){const n=this.sourceBuffers.indexOf(b);if(n>=0)this.sourceBuffers.splice(n,1)}
    endOfStream(){this.sourceBuffers.forEach(b=>b.flush());this.readyState='ended';evt(this,'sourceended')}
  }
  URL.createObjectURL=value=>{
    if(!(value instanceof MediaSource))return make(value);
    const url=make(new Blob([]));
    sources.set(url,value);
    return url;
  };
  URL.revokeObjectURL=url=>{sources.delete(url);release(url)};
  Object.defineProperty(HTMLMediaElement.prototype,'src',{...desc,set(value){
    const source=sources.get(String(value));
    if(!source)return desc.set.call(this,value);
    stats.attached++;source.element=this;
    setTimeout(()=>{source.readyState='open';evt(source,'sourceopen')},0);
  }});
  Object.assign(window,{MediaSource,SourceBuffer});
})();
