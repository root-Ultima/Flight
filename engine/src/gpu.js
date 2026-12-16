// Probe-only WebGL 2 shader, drawing buffer resize and readback.
(() => {
  const canvas = document.createElement("canvas");
  const gl = canvas.getContext("webgl2", { antialias: false });
  if (!gl) return false;
  const program = gl.createProgram();
  function shader(type, source) {
    const shader = gl.createShader(type);
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS))
      throw Error(gl.getShaderInfoLog(shader));
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  try {
    shader(
      gl.VERTEX_SHADER,
      `#version 300 es
 const vec2 points[3]=vec2[3](vec2(-1,-1),vec2(3,-1),vec2(-1,3));
 void main(){gl_Position=vec4(points[gl_VertexID],0,1);}`,
    );
    shader(
      gl.FRAGMENT_SHADER,
      `#version 300 es
 precision highp float;
 uniform vec4 ink;
 out vec4 pixel;
 void main(){pixel=ink;}`,
    );
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return false;
    gl.useProgram(program);
    const ink = gl.getUniformLocation(program, "ink");
    for (const [w, h, red] of [
      [32, 16, 1],
      [127, 91, 0],
    ]) {
      canvas.width = w;
      canvas.height = h;
      if (gl.drawingBufferWidth !== w || gl.drawingBufferHeight !== h)
        return false;
      gl.viewport(0, 0, w, h);
      gl.uniform4f(ink, red, 1 - red, 0, 1);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      const pixel = new Uint8Array(4);
      gl.readPixels(w - 1, h - 1, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
      if (
        gl.getError() !== gl.NO_ERROR ||
        pixel[0] !== red * 255 ||
        pixel[1] !== 255 - red * 255 ||
        pixel[2] !== 0 ||
        pixel[3] !== 255
      )
        return false;
    }
    return true;
  } finally {
    gl.deleteProgram(program);
  }
})();
