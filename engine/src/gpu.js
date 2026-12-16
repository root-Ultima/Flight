(()=>{const a=document.querySelector('canvas'),v=document.querySelector('video');let gl=false;
if(!window.__flightProbe){try{const g=document.createElement('canvas').getContext('webgl2');if(g){g.clearColor(1,0,0,1);g.clear(g.COLOR_BUFFER_BIT);let p=new Uint8Array(4);g.readPixels(0,0,1,1,g.RGBA,g.UNSIGNED_BYTE,p);gl=p[0]===255&&p[3]===255}}catch{}window.__flightProbe={gl}}
return window.__flightProbe.gl})()
