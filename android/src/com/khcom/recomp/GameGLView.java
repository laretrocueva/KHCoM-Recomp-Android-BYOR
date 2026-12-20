package com.khcom.recomp;

import android.content.Context;
import android.opengl.GLES20;
import android.opengl.GLSurfaceView;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.opengles.GL10;

public final class GameGLView extends GLSurfaceView implements GLSurfaceView.Renderer {
    public static final int SHADER_FHD_2DHD     = 0; // FHD 2D-HD: Vector edges + 2.5D Sobel lighting + KH Bloom + Filmic
    public static final int SHADER_FHD_VECTOR   = 1; // FHD 2D Vector: Clean HD edge reconstruction + CAS sharpening
    public static final int SHADER_DOTMATRIX    = 2; // Authentic GBA Color Dot-Matrix (RGB subpixels + rounded LCD dots)
    public static final int SHADER_SHARP_PIXEL  = 3; // Crisp sub-pixel sharp scaling
    public static final int SHADER_LCD_GRID     = 4; // GBA LCD 3x subpixel grid
    public static final int SHADER_CRT          = 5; // Warm CRT scanlines + vignette
    public static final int SHADER_SMOOTH       = 6; // Classic smooth bilinear
    public static final int SHADER_COUNT        = 7;

    public static final int ASPECT_ORIGINAL   = 0; // 3:2
    public static final int ASPECT_WIDESCREEN = 1; // Adaptive Widescreen (zero bars)
    public static final int ASPECT_FILL       = 2; // Stretch fill

    private static final int MAX_W = 288;
    private static final int MAX_H = 160;

    private final Object frameLock = new Object();
    private final IntBuffer[] pixelBufs = new IntBuffer[] {
        ByteBuffer.allocateDirect(MAX_W * MAX_H * 4).order(ByteOrder.nativeOrder()).asIntBuffer(),
        ByteBuffer.allocateDirect(MAX_W * MAX_H * 4).order(ByteOrder.nativeOrder()).asIntBuffer()
    };
    private int writeIdx = 0;
    private int readIdx = 1;
    private int frameW = 240;
    private int frameH = 160;
    private int texAllocW = 0;
    private int texAllocH = 0;
    private boolean frameDirty = false;

    private volatile int shaderMode = SHADER_FHD_2DHD;
    private volatile int aspectMode = ASPECT_WIDESCREEN;
    private volatile boolean smoothMotion = true;

    private int program = 0;
    private int texCurId = 0;
    private int texPrevId = 0;
    private int viewW = 1, viewH = 1;
    private FloatBuffer quadBuf;

    private static final String VERT_SHADER =
        "attribute vec2 aPos;\n" +
        "attribute vec2 aUv;\n" +
        "varying vec2 vUv;\n" +
        "void main() {\n" +
        "  vUv = aUv;\n" +
        "  gl_Position = vec4(aPos, 0.0, 1.0);\n" +
        "}\n";

    private static final String FRAG_SHADER =
        "precision highp float;\n" +
        "uniform sampler2D uTex;\n" +
        "uniform sampler2D uPrevTex;\n" +
        "uniform vec2 uTexSize;\n" +
        "uniform int uShader;\n" +
        "uniform int uSmoothMotion;\n" +
        "varying vec2 vUv;\n" +
        "\n" +
        "float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }\n" +
        "float colDist(vec3 a, vec3 b) { vec3 d = abs(a - b); return dot(d, vec3(0.35, 0.45, 0.20)); }\n" +
        "\n" +
        "// High-quality directional edge vector upscaler (xBR/ScaleFX-inspired)\n" +
        "vec3 sampleVectorFHD(vec2 uv, vec2 px, out vec3 outN, out vec3 outS, out vec3 outW, out vec3 outE, out vec3 outGlow) {\n" +
        "  vec2 texel = uv * uTexSize;\n" +
        "  vec2 f = fract(texel) - 0.5;\n" +
        "  vec2 center = (floor(texel) + 0.5) * px;\n" +
        "\n" +
        "  vec3 C  = texture2D(uTex, center).rgb;\n" +
        "  vec3 N  = texture2D(uTex, center + vec2(0.0, -px.y)).rgb;\n" +
        "  vec3 S  = texture2D(uTex, center + vec2(0.0,  px.y)).rgb;\n" +
        "  vec3 W  = texture2D(uTex, center + vec2(-px.x, 0.0)).rgb;\n" +
        "  vec3 E  = texture2D(uTex, center + vec2( px.x, 0.0)).rgb;\n" +
        "  vec3 NW = texture2D(uTex, center + vec2(-px.x, -px.y)).rgb;\n" +
        "  vec3 NE = texture2D(uTex, center + vec2( px.x, -px.y)).rgb;\n" +
        "  vec3 SW = texture2D(uTex, center + vec2(-px.x,  px.y)).rgb;\n" +
        "  vec3 SE = texture2D(uTex, center + vec2( px.x,  px.y)).rgb;\n" +
        "\n" +
        "  outN = N; outS = S; outW = W; outE = E;\n" +
        "  outGlow = (N + S + W + E + NW + NE + SW + SE) * 0.125;\n" +
        "\n" +
        "  // Smooth diagonal & 2:1 slope reconstruction\n" +
        "  vec3 res = C;\n" +
        "  float dNW = colDist(N, W);\n" +
        "  float dNE = colDist(N, E);\n" +
        "  float dSW = colDist(S, W);\n" +
        "  float dSE = colDist(S, E);\n" +
        "\n" +
        "  if (f.x < 0.0 && f.y < 0.0 && dNW < 0.16 && colDist(C, N) > 0.08 && colDist(C, NW) > 0.08) {\n" +
        "    float edge = clamp((-f.x - f.y - 0.28) * 3.0, 0.0, 1.0);\n" +
        "    res = mix(res, (N + W) * 0.5, smoothstep(0.0, 1.0, edge));\n" +
        "  } else if (f.x >= 0.0 && f.y < 0.0 && dNE < 0.16 && colDist(C, N) > 0.08 && colDist(C, NE) > 0.08) {\n" +
        "    float edge = clamp((f.x - f.y - 0.28) * 3.0, 0.0, 1.0);\n" +
        "    res = mix(res, (N + E) * 0.5, smoothstep(0.0, 1.0, edge));\n" +
        "  } else if (f.x < 0.0 && f.y >= 0.0 && dSW < 0.16 && colDist(C, S) > 0.08 && colDist(C, SW) > 0.08) {\n" +
        "    float edge = clamp((-f.x + f.y - 0.28) * 3.0, 0.0, 1.0);\n" +
        "    res = mix(res, (S + W) * 0.5, smoothstep(0.0, 1.0, edge));\n" +
        "  } else if (f.x >= 0.0 && f.y >= 0.0 && dSE < 0.16 && colDist(C, S) > 0.08 && colDist(C, SE) > 0.08) {\n" +
        "    float edge = clamp((f.x + f.y - 0.28) * 3.0, 0.0, 1.0);\n" +
        "    res = mix(res, (S + E) * 0.5, smoothstep(0.0, 1.0, edge));\n" +
        "  }\n" +
        "\n" +
        "  // Contrast-Adaptive Sharpening (CAS-lite) so FHD art looks painted, never blurry\n" +
        "  vec3 mn = min(min(min(N, S), min(W, E)), C);\n" +
        "  vec3 mx = max(max(max(N, S), max(W, E)), C);\n" +
        "  vec3 blur = (N + S + W + E) * 0.25;\n" +
        "  res = clamp(res + (res - blur) * 0.28, mn, mx);\n" +
        "  return res;\n" +
        "}\n" +
        "\n" +
        "vec3 filmicGrade(vec3 c) {\n" +
        "  // Gentle ACES-inspired contrast & KH vibrant saturation\n" +
        "  c = clamp((c * (2.2 * c + 0.08)) / (c * (2.1 * c + 0.18) + 0.04), 0.0, 1.0);\n" +
        "  float l = luma(c);\n" +
        "  return clamp(mix(vec3(l), c, 1.12), 0.0, 1.0);\n" +
        "}\n" +
        "\n" +
        "void main() {\n" +
        "  vec2 px = 1.0 / uTexSize;\n" +
        "  vec3 col;\n" +
        "  if (uShader == 0) {\n" +
        "    // FHD 2D-HD: Vector Edges + 2.5D Sobel Normal Relief + KH Golden Bloom + Depth Vignette\n" +
        "    vec3 N, S, W, E, glow;\n" +
        "    col = sampleVectorFHD(vUv, px, N, S, W, E, glow);\n" +
        "\n" +
        "    // Real-time 2.5D normal map from luminance gradient (Octopath / HD-2D tactile volume)\n" +
        "    float gx = luma(E) - luma(W);\n" +
        "    float gy = luma(S) - luma(N);\n" +
        "    vec3 normal = normalize(vec3(-gx * 2.2, -gy * 2.2, 1.0));\n" +
        "    vec3 lightDir = normalize(vec3(-0.45, -0.55, 0.70));\n" +
        "    float ndl = clamp(dot(normal, lightDir), 0.0, 1.0);\n" +
        "    float relief = mix(0.90, 1.14, ndl);\n" +
        "    // Subtle golden rim highlight on sprite & card edges\n" +
        "    float edgeMag = clamp(length(vec2(gx, gy)) * 1.6, 0.0, 1.0);\n" +
        "    col = col * relief + vec3(1.0, 0.94, 0.80) * (edgeMag * 0.06);\n" +
        "\n" +
        "    // Soft multi-radius KH bloom on bright magic/cards/Castle Oblivion highlights\n" +
        "    vec3 glowFar = (texture2D(uTex, vUv + vec2(-px.x * 2.0, -px.y * 2.0)).rgb +\n" +
        "                    texture2D(uTex, vUv + vec2( px.x * 2.0, -px.y * 2.0)).rgb +\n" +
        "                    texture2D(uTex, vUv + vec2(-px.x * 2.0,  px.y * 2.0)).rgb +\n" +
        "                    texture2D(uTex, vUv + vec2( px.x * 2.0,  px.y * 2.0)).rgb) * 0.25;\n" +
        "    vec3 bloom = max(vec3(0.0), (glow * 0.6 + glowFar * 0.4) - vec3(0.64));\n" +
        "    col += bloom * vec3(1.05, 0.98, 0.88) * 0.42;\n" +
        "\n" +
        "    // Subtle HD-2D atmospheric vignette for 3D depth\n" +
        "    vec2 vc = vUv - 0.5;\n" +
        "    float vig = clamp(1.04 - dot(vc, vc) * 0.36, 0.82, 1.0);\n" +
        "    col = filmicGrade(col * vig);\n" +
        "  } else if (uShader == 1) {\n" +
        "    // FHD 2D Vector (Ultra Clean modern 2D remaster without 2.5D relief)\n" +
        "    vec3 N, S, W, E, glow;\n" +
        "    col = sampleVectorFHD(vUv, px, N, S, W, E, glow);\n" +
        "    vec3 bloom = max(vec3(0.0), glow - vec3(0.72));\n" +
        "    col = clamp(col + bloom * 0.22, 0.0, 1.0);\n" +
        "  } else if (uShader == 2) {\n" +
        "    // GBA Color Dot-Matrix (AGS-101 style: rounded pixel dots + RGB color subpixels)\n" +
        "    vec2 p = vUv * uTexSize;\n" +
        "    vec2 cell = fract(p);\n" +
        "    vec2 center = (floor(p) + 0.5) * px;\n" +
        "    vec3 base = texture2D(uTex, center).rgb;\n" +
        "    // Rounded dot-matrix aperture mask\n" +
        "    vec2 d = abs(cell - 0.5) * 2.0;\n" +
        "    float dotMask = smoothstep(1.02, 0.72, max(d.x, d.y)) * smoothstep(1.22, 0.85, length(d));\n" +
        "    // Color RGB subpixel triad inside each GBA dot\n" +
        "    vec3 sub = vec3(\n" +
        "      smoothstep(0.0, 0.12, cell.x) * smoothstep(0.44, 0.28, cell.x),\n" +
        "      smoothstep(0.26, 0.40, cell.x) * smoothstep(0.74, 0.60, cell.x),\n" +
        "      smoothstep(0.56, 0.72, cell.x) * smoothstep(1.0, 0.88, cell.x)\n" +
        "    );\n" +
        "    vec3 triad = mix(vec3(1.0), 0.78 + sub * 0.44, 0.65);\n" +
        "    col = clamp(base * triad * mix(0.32, 1.24, dotMask), 0.0, 1.0);\n" +
        "  } else if (uShader == 3) {\n" +
        "    // Sharp Pixel HD\n" +
        "    vec2 p = vUv * uTexSize;\n" +
        "    vec2 f = fract(p);\n" +
        "    vec2 sharp = clamp((f - 0.5) * 4.5 + 0.5, 0.0, 1.0);\n" +
        "    col = texture2D(uTex, (floor(p) + sharp) * px).rgb;\n" +
        "  } else if (uShader == 4) {\n" +
        "    // GBA LCD 3x Grid\n" +
        "    col = texture2D(uTex, vUv).rgb;\n" +
        "    vec2 cell = fract(vUv * uTexSize);\n" +
        "    float gx = smoothstep(0.0, 0.14, cell.x) * smoothstep(1.0, 0.86, cell.x);\n" +
        "    float gy = smoothstep(0.0, 0.14, cell.y) * smoothstep(1.0, 0.86, cell.y);\n" +
        "    col *= mix(0.80, 1.06, gx * gy);\n" +
        "  } else if (uShader == 5) {\n" +
        "    // CRT Scanlines + subtle curvature + vignette\n" +
        "    vec2 cc = vUv - 0.5;\n" +
        "    float dist2 = dot(cc, cc);\n" +
        "    vec2 cuv = vUv + cc * dist2 * 0.14;\n" +
        "    if (cuv.x < 0.0 || cuv.x > 1.0 || cuv.y < 0.0 || cuv.y > 1.0) {\n" +
        "      col = vec3(0.01, 0.015, 0.03);\n" +
        "    } else {\n" +
        "      col = texture2D(uTex, cuv).rgb;\n" +
        "      float scan = 0.84 + 0.16 * cos(cuv.y * uTexSize.y * 6.2831853);\n" +
        "      float vig = clamp(1.05 - dist2 * 0.9, 0.65, 1.0);\n" +
        "      col *= scan * vig;\n" +
        "    }\n" +
        "  } else {\n" +
        "    // Smooth bilinear\n" +
        "    col = texture2D(uTex, vUv).rgb;\n" +
        "  }\n" +
        "  if (uSmoothMotion == 1) {\n" +
        "    // Subtle motion-adaptive micro-blend for silky 60Hz fluidity on 30fps animations/FMVs\n" +
        "    vec3 prev = texture2D(uPrevTex, vUv).rgb;\n" +
        "    float diff = colDist(col, prev);\n" +
        "    float blend = smoothstep(0.02, 0.25, diff) * (1.0 - smoothstep(0.45, 0.85, diff)) * 0.16;\n" +
        "    col = mix(col, prev, blend);\n" +
        "  }\n" +
        "  gl_FragColor = vec4(col, 1.0);\n" +
        "}\n";

    public GameGLView(Context context) {
        super(context);
        setEGLContextClientVersion(2);
        setRenderer(this);
        setRenderMode(RENDERMODE_WHEN_DIRTY);

        float[] quad = new float[] {
            -1f,  1f,  0f, 0f,
            -1f, -1f,  0f, 1f,
             1f,  1f,  1f, 0f,
             1f, -1f,  1f, 1f,
        };
        quadBuf = ByteBuffer.allocateDirect(quad.length * 4)
            .order(ByteOrder.nativeOrder()).asFloatBuffer();
        quadBuf.put(quad).position(0);
    }

    public void setShaderMode(int mode) {
        this.shaderMode = mode % SHADER_COUNT;
        requestRender();
    }

    public void setAspectMode(int mode) {
        this.aspectMode = mode;
        requestRender();
    }

    public void setSmoothMotion(boolean enabled) {
        this.smoothMotion = enabled;
        requestRender();
    }

    public void submitFrame(int[] pixels, int w, int h) {
        // Copy into back buffer OUTSIDE lock (zero stall with GL render thread!)
        IntBuffer dst = pixelBufs[writeIdx];
        dst.position(0);
        dst.put(pixels, 0, w * h);
        dst.position(0);
        synchronized (frameLock) {
            int tmp = readIdx;
            readIdx = writeIdx;
            writeIdx = tmp;
            frameW = w;
            frameH = h;
            frameDirty = true;
        }
        requestRender();
    }

    @Override
    public void onSurfaceCreated(GL10 gl, EGLConfig config) {
        int vs = compileShader(GLES20.GL_VERTEX_SHADER, VERT_SHADER);
        int fs = compileShader(GLES20.GL_FRAGMENT_SHADER, FRAG_SHADER);
        program = GLES20.glCreateProgram();
        GLES20.glAttachShader(program, vs);
        GLES20.glAttachShader(program, fs);
        GLES20.glLinkProgram(program);

        int[] tex = new int[2];
        GLES20.glGenTextures(2, tex, 0);
        texCurId = tex[0];
        texPrevId = tex[1];
        for (int id : tex) {
            GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, id);
            GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_WRAP_S, GLES20.GL_CLAMP_TO_EDGE);
            GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_WRAP_T, GLES20.GL_CLAMP_TO_EDGE);
            GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR);
            GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR);
        }
        texAllocW = 0;
        texAllocH = 0;
    }

    @Override
    public void onSurfaceChanged(GL10 gl, int width, int height) {
        viewW = Math.max(1, width);
        viewH = Math.max(1, height);
    }

    @Override
    public void onDrawFrame(GL10 gl) {
        GLES20.glClearColor(0.03f, 0.04f, 0.08f, 1.0f);
        GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT);

        int curW, curH;
        synchronized (frameLock) {
            curW = frameW;
            curH = frameH;
            if (frameDirty) {
                // Swap current/previous textures for zero-copy previous-frame history!
                int swap = texPrevId;
                texPrevId = texCurId;
                texCurId = swap;

                IntBuffer src = pixelBufs[readIdx];
                src.position(0);
                if (curW != texAllocW || curH != texAllocH) {
                    // Allocate both textures once on resolution change
                    GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, texPrevId);
                    GLES20.glTexImage2D(GLES20.GL_TEXTURE_2D, 0, GLES20.GL_RGBA, curW, curH, 0, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, src);
                    src.position(0);
                    GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, texCurId);
                    GLES20.glTexImage2D(GLES20.GL_TEXTURE_2D, 0, GLES20.GL_RGBA, curW, curH, 0, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, src);
                    texAllocW = curW;
                    texAllocH = curH;
                } else {
                    // Fast in-place GPU upload (no texture reallocation!)
                    GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, texCurId);
                    GLES20.glTexSubImage2D(GLES20.GL_TEXTURE_2D, 0, 0, 0, curW, curH, GLES20.GL_RGBA, GLES20.GL_UNSIGNED_BYTE, src);
                }
                frameDirty = false;
            }
        }

        int vpX = 0, vpY = 0, vpW = viewW, vpH = viewH;
        if (aspectMode == ASPECT_ORIGINAL) {
            float targetAspect = (float) curW / (float) curH;
            float viewAspect = (float) viewW / (float) viewH;
            if (viewAspect > targetAspect) {
                vpW = Math.round(viewH * targetAspect);
                vpX = (viewW - vpW) / 2;
            } else {
                vpH = Math.round(viewW / targetAspect);
                vpY = (viewH - vpH) / 2;
            }
        }
        GLES20.glViewport(vpX, vpY, vpW, vpH);

        GLES20.glUseProgram(program);
        int aPos = GLES20.glGetAttribLocation(program, "aPos");
        int aUv  = GLES20.glGetAttribLocation(program, "aUv");
        int uTex = GLES20.glGetUniformLocation(program, "uTex");
        int uPrevTex = GLES20.glGetUniformLocation(program, "uPrevTex");
        int uTexSize = GLES20.glGetUniformLocation(program, "uTexSize");
        int uShader = GLES20.glGetUniformLocation(program, "uShader");
        int uSmooth = GLES20.glGetUniformLocation(program, "uSmoothMotion");

        int filter = (shaderMode <= SHADER_DOTMATRIX || shaderMode == SHADER_LCD_GRID)
            ? GLES20.GL_NEAREST : GLES20.GL_LINEAR;

        GLES20.glActiveTexture(GLES20.GL_TEXTURE0);
        GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, texCurId);
        GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MIN_FILTER, filter);
        GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MAG_FILTER, filter);

        GLES20.glActiveTexture(GLES20.GL_TEXTURE1);
        GLES20.glBindTexture(GLES20.GL_TEXTURE_2D, texPrevId);
        GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR);
        GLES20.glTexParameteri(GLES20.GL_TEXTURE_2D, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR);

        GLES20.glUniform1i(uTex, 0);
        GLES20.glUniform1i(uPrevTex, 1);
        GLES20.glUniform2f(uTexSize, (float) curW, (float) curH);
        GLES20.glUniform1i(uShader, shaderMode);
        GLES20.glUniform1i(uSmooth, smoothMotion ? 1 : 0);

        quadBuf.position(0);
        GLES20.glEnableVertexAttribArray(aPos);
        GLES20.glVertexAttribPointer(aPos, 2, GLES20.GL_FLOAT, false, 16, quadBuf);

        quadBuf.position(2);
        GLES20.glEnableVertexAttribArray(aUv);
        GLES20.glVertexAttribPointer(aUv, 2, GLES20.GL_FLOAT, false, 16, quadBuf);

        GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4);
    }

    private static int compileShader(int type, String src) {
        int s = GLES20.glCreateShader(type);
        GLES20.glShaderSource(s, src);
        GLES20.glCompileShader(s);
        return s;
    }
}
