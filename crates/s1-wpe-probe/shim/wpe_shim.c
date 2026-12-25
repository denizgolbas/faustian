/* UI-S1.5 probe: the smallest C layer between Rust and WPE WebKit (libwpe + WPEBackend-fdo,
 * exportable view backend). Our own code (MIT, like the crate); WPE is only linked dynamically.
 *
 * probe_run() blocks on the calling thread and runs the GLib default main loop there. The other
 * probe_* calls may come from any thread: they hand their work to that loop.
 *
 * Two export modes, chosen by probe_run's `egl_mode`:
 *
 * SHM (default): wpe_fdo_initialize_shm(). WPEBackend-fdo then builds its SHM implementation,
 * which offers clients only wl_shm and exports only SHM buffers: export_shm_buffer is the only
 * callback that can fire, on any machine. The bytes are handed to Rust synchronously, then the
 * buffer is released and the next frame is allowed.
 *
 * EGL (the dmabuf attempt): wpe_fdo_initialize_for_egl_display() with a surfaceless Mesa EGL
 * display. This is the mode in which WPEBackend-fdo offers linux-dmabuf and wl_drm to the web
 * process. Whatever arrives is reported: a dmabuf (size, fourcc, modifier, planes), a wl_buffer
 * that is really SHM (then copied and drawn like the SHM mode), or another wl_buffer, for which
 * an EGLImage is created and destroyed again. The attempt ends at "we hold it": nothing is
 * imported into GPUI. */

#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <wayland-server.h>
#include <wpe/fdo-egl.h>
#include <wpe/fdo.h>
#include <wpe/unstable/fdo-shm.h>
#include <wpe/webkit.h>

#ifndef EGL_WAYLAND_BUFFER_WL
#define EGL_WAYLAND_BUFFER_WL 0x31D5
#endif

typedef void (*probe_frame_fn)(void *ud, const char *via, const uint8_t *data, uint32_t width,
                               uint32_t height, uint32_t stride, uint32_t format);
typedef void (*probe_event_fn)(void *ud, const char *kind, const char *text);

struct probe {
    struct wpe_view_backend_exportable_fdo *exportable;
    WebKitWebView *view;
    GMainLoop *loop;
    probe_frame_fn on_frame;
    probe_event_fn on_event;
    void *ud;
    EGLDisplay egl; /* EGL mode only */
    int button1_down;
    unsigned long dmabufs, egl_buffers, shm_buffers;
};

static void *xcalloc(size_t n, size_t size)
{
    void *ptr = calloc(n, size);
    if (!ptr) {
        fprintf(stderr, "wpe_shim: out of memory\n");
        abort();
    }
    return ptr;
}

/* Reports the first three and then every 120th of a kind, so a 30 s run stays readable. */
static int worth_reporting(unsigned long n) { return n <= 3 || n % 120 == 0; }

static void report(struct probe *p, const char *kind, const char *fmt, ...) G_GNUC_PRINTF(3, 4);
static void report(struct probe *p, const char *kind, const char *fmt, ...)
{
    char text[1024];
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(text, sizeof text, fmt, ap);
    va_end(ap);
    p->on_event(p->ud, kind, text);
}

static void hand_over_shm(struct probe *p, const char *via, struct wl_shm_buffer *buf)
{
    wl_shm_buffer_begin_access(buf);
    p->on_frame(p->ud, via, wl_shm_buffer_get_data(buf), (uint32_t)wl_shm_buffer_get_width(buf),
                (uint32_t)wl_shm_buffer_get_height(buf), (uint32_t)wl_shm_buffer_get_stride(buf),
                wl_shm_buffer_get_format(buf));
    wl_shm_buffer_end_access(buf);
}

struct probe_task {
    struct probe *probe;
    int kind; /* 0 pointer, 1 key, 2 size, 3 quit */
    struct wpe_input_pointer_event pointer;
    struct wpe_input_keyboard_event key;
    uint32_t width, height;
};

static void export_shm(void *data, struct wpe_fdo_shm_exported_buffer *exported)
{
    struct probe *p = data;
    hand_over_shm(p, "shm_export", wpe_fdo_shm_exported_buffer_get_shm_buffer(exported));
    wpe_view_backend_exportable_fdo_dispatch_release_shm_exported_buffer(p->exportable, exported);
    wpe_view_backend_exportable_fdo_dispatch_frame_complete(p->exportable);
}

static void export_resource(void *data, struct wl_resource *resource)
{
    struct probe *p = data;
    struct wl_shm_buffer *shm = wl_shm_buffer_get(resource);
    if (shm) {
        /* The web process could not use dmabuf or wl_drm and fell back to wl_shm. */
        if (worth_reporting(++p->shm_buffers))
            report(p, "export", "buffer_resource #%lu is wl_shm %dx%d stride %d format %u", p->shm_buffers,
                   wl_shm_buffer_get_width(shm), wl_shm_buffer_get_height(shm),
                   wl_shm_buffer_get_stride(shm), wl_shm_buffer_get_format(shm));
        hand_over_shm(p, "egl_mode_shm_buffer", shm);
    } else {
        ++p->egl_buffers;
        PFNEGLCREATEIMAGEKHRPROC create = (PFNEGLCREATEIMAGEKHRPROC)eglGetProcAddress("eglCreateImageKHR");
        PFNEGLDESTROYIMAGEKHRPROC destroy = (PFNEGLDESTROYIMAGEKHRPROC)eglGetProcAddress("eglDestroyImageKHR");
        EGLImageKHR image = EGL_NO_IMAGE_KHR;
        if (create && p->egl != EGL_NO_DISPLAY)
            image = create(p->egl, EGL_NO_CONTEXT, EGL_WAYLAND_BUFFER_WL, (EGLClientBuffer)resource, NULL);
        if (worth_reporting(p->egl_buffers))
            report(p, "export", "buffer_resource #%lu is not wl_shm; EGLImage from it: %s (EGL error 0x%x)",
                   p->egl_buffers, image != EGL_NO_IMAGE_KHR ? "held" : "failed", eglGetError());
        if (image != EGL_NO_IMAGE_KHR && destroy)
            destroy(p->egl, image);
    }
    wpe_view_backend_exportable_fdo_dispatch_release_buffer(p->exportable, resource);
    wpe_view_backend_exportable_fdo_dispatch_frame_complete(p->exportable);
}

static void export_dmabuf(void *data, struct wpe_view_backend_exportable_fdo_dmabuf_resource *res)
{
    struct probe *p = data;
    if (worth_reporting(++p->dmabufs)) {
        uint32_t f = res->format;
        report(p, "export",
               "dmabuf #%lu held: %ux%u fourcc %c%c%c%c planes %u fd0 %d stride0 %u offset0 %u modifier0 0x%016llx",
               p->dmabufs, res->width, res->height, (char)(f & 0xff), (char)((f >> 8) & 0xff),
               (char)((f >> 16) & 0xff), (char)(f >> 24), res->n_planes, res->fds[0], res->strides[0],
               res->offsets[0], (unsigned long long)res->modifiers[0]);
    }
    wpe_view_backend_exportable_fdo_dispatch_release_buffer(p->exportable, res->buffer_resource);
    wpe_view_backend_exportable_fdo_dispatch_frame_complete(p->exportable);
}

static const struct wpe_view_backend_exportable_fdo_client exportable_client = {
    .export_buffer_resource = export_resource,
    .export_dmabuf_resource = export_dmabuf,
    .export_shm_buffer = export_shm,
};

static void on_script_message(WebKitUserContentManager *ucm, JSCValue *value, gpointer data)
{
    (void)ucm;
    struct probe *p = data;
    char *text = jsc_value_to_string(value);
    p->on_event(p->ud, "page", text);
    g_free(text);
}

static gboolean on_load_failed(WebKitWebView *view, WebKitLoadEvent ev, char *uri, GError *err,
                               gpointer data)
{
    (void)view;
    (void)ev;
    (void)uri;
    struct probe *p = data;
    p->on_event(p->ud, "load_failed", err ? err->message : "");
    return FALSE;
}

static void on_web_process_terminated(WebKitWebView *view, WebKitWebProcessTerminationReason r,
                                      gpointer data)
{
    (void)view;
    struct probe *p = data;
    p->on_event(p->ud, "web_process_terminated", r == WEBKIT_WEB_PROCESS_CRASHED ? "crashed" : "other");
}

static gboolean run_task(gpointer data)
{
    struct probe_task *t = data;
    struct probe *p = t->probe;
    struct wpe_view_backend *backend = wpe_view_backend_exportable_fdo_get_view_backend(p->exportable);
    switch (t->kind) {
    case 0:
        /* WPE wants the held buttons on every pointer event, motion included (drag selection). */
        if (t->pointer.type == wpe_input_pointer_event_type_button && t->pointer.button == 1)
            p->button1_down = t->pointer.state != 0;
        t->pointer.modifiers = p->button1_down ? wpe_input_pointer_modifier_button1 : 0;
        wpe_view_backend_dispatch_pointer_event(backend, &t->pointer);
        break;
    case 1:
        wpe_view_backend_dispatch_keyboard_event(backend, &t->key);
        break;
    case 2:
        wpe_view_backend_dispatch_set_size(backend, t->width, t->height);
        break;
    case 3:
        g_main_loop_quit(p->loop);
        break;
    }
    return G_SOURCE_REMOVE;
}

static void post(struct probe_task *t)
{
    /* An idle source, not g_main_context_invoke: invoke runs the task right away on the calling
     * thread when no thread owns the context (before the loop starts or after it ends). */
    g_idle_add_full(G_PRIORITY_DEFAULT, run_task, t, free);
}

static uint32_t now_ms(void) { return (uint32_t)(g_get_monotonic_time() / 1000); }

void probe_pointer(struct probe *p, uint32_t type, int x, int y, uint32_t button, uint32_t state)
{
    struct probe_task *t = xcalloc(1, sizeof *t);
    t->probe = p;
    t->kind = 0;
    t->pointer.type = type == 1 ? wpe_input_pointer_event_type_button : wpe_input_pointer_event_type_motion;
    t->pointer.time = now_ms();
    t->pointer.x = x;
    t->pointer.y = y;
    t->pointer.button = button;
    t->pointer.state = state;
    post(t);
}

void probe_key(struct probe *p, uint32_t keysym, int pressed)
{
    struct probe_task *t = xcalloc(1, sizeof *t);
    t->probe = p;
    t->kind = 1;
    t->key.time = now_ms();
    t->key.key_code = keysym;
    t->key.pressed = pressed != 0;
    post(t);
}

void probe_resize(struct probe *p, uint32_t width, uint32_t height)
{
    struct probe_task *t = xcalloc(1, sizeof *t);
    t->probe = p;
    t->kind = 2;
    t->width = width;
    t->height = height;
    post(t);
}

void probe_quit(struct probe *p)
{
    struct probe_task *t = xcalloc(1, sizeof *t);
    t->probe = p;
    t->kind = 3;
    post(t);
}

/* "webkit=2.48.3 libwpe=1.16.2 fdo=1.16.0" */
void probe_versions(char *out, size_t len)
{
    snprintf(out, len, "webkit=%u.%u.%u libwpe=%u.%u.%u fdo=%u.%u.%u", webkit_get_major_version(),
             webkit_get_minor_version(), webkit_get_micro_version(), wpe_get_major_version(),
             wpe_get_minor_version(), wpe_get_micro_version(), wpe_fdo_get_major_version(),
             wpe_fdo_get_minor_version(), wpe_fdo_get_micro_version());
}

static int has_ext(const char *list, const char *name)
{
    size_t n = strlen(name);
    for (const char *at = list; at && (at = strstr(at, name)); at += n)
        if ((at == list || at[-1] == ' ') && (at[n] == ' ' || at[n] == '\0'))
            return 1;
    return 0;
}

/* The EGL mode's display: surfaceless Mesa (no window system, no DRM device needed), else the
 * default display. Reports what it found. Returns 0 when WPEBackend-fdo accepted it. */
static int init_egl(struct probe *p)
{
    const char *client = eglQueryString(EGL_NO_DISPLAY, EGL_EXTENSIONS);
    report(p, "egl", "client extensions: platform_surfaceless=%d platform_device=%d platform_gbm=%d",
           has_ext(client, "EGL_MESA_platform_surfaceless"), has_ext(client, "EGL_EXT_platform_device"),
           has_ext(client, "EGL_KHR_platform_gbm") || has_ext(client, "EGL_MESA_platform_gbm"));
    PFNEGLGETPLATFORMDISPLAYEXTPROC get_platform_display =
        (PFNEGLGETPLATFORMDISPLAYEXTPROC)eglGetProcAddress("eglGetPlatformDisplayEXT");
    const char *which = "surfaceless";
    p->egl = EGL_NO_DISPLAY;
    if (get_platform_display && has_ext(client, "EGL_MESA_platform_surfaceless"))
        p->egl = get_platform_display(EGL_PLATFORM_SURFACELESS_MESA, EGL_DEFAULT_DISPLAY, NULL);
    if (p->egl == EGL_NO_DISPLAY) {
        which = "default";
        p->egl = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    }
    EGLint major = 0, minor = 0;
    if (p->egl == EGL_NO_DISPLAY || !eglInitialize(p->egl, &major, &minor)) {
        report(p, "egl_init", "failed: no EGL display (%s), EGL error 0x%x", which, eglGetError());
        return 1;
    }
    const char *ext = eglQueryString(p->egl, EGL_EXTENSIONS);
    report(p, "egl", "display %s, EGL %d.%d, vendor %s, WL_bind_wayland_display=%d "
           "EXT_image_dma_buf_import=%d EXT_image_dma_buf_import_modifiers=%d MESA_image_dma_buf_export=%d "
           "MESA_drm_image=%d KHR_image_base=%d",
           which, major, minor, eglQueryString(p->egl, EGL_VENDOR),
           has_ext(ext, "EGL_WL_bind_wayland_display"), has_ext(ext, "EGL_EXT_image_dma_buf_import"),
           has_ext(ext, "EGL_EXT_image_dma_buf_import_modifiers"),
           has_ext(ext, "EGL_MESA_image_dma_buf_export"), has_ext(ext, "EGL_MESA_drm_image"),
           has_ext(ext, "EGL_KHR_image_base"));
    if (!wpe_fdo_initialize_for_egl_display(p->egl)) {
        report(p, "egl_init", "failed: wpe_fdo_initialize_for_egl_display returned false (%s display)", which);
        return 1;
    }
    report(p, "egl_init", "ok: wpe_fdo_initialize_for_egl_display accepted the %s display", which);
    return 0;
}

/* Runs until probe_quit(). `started` gets the handle for the probe_* calls before the loop
 * starts; on a setup error it gets NULL and the reason goes to on_event("error", ...). */
int probe_run(uint32_t width, uint32_t height, const char *html, int egl_mode, probe_frame_fn on_frame,
              probe_event_fn on_event, void (*started)(void *ud, struct probe *p), void *ud)
{
    /* Lives until process exit: tasks may still be queued for it when the loop ends. */
    struct probe *pp = xcalloc(1, sizeof *pp);
    pp->egl = EGL_NO_DISPLAY;
    pp->on_frame = on_frame;
    pp->on_event = on_event;
    pp->ud = ud;
    if (!wpe_loader_init("libWPEBackend-fdo-1.0.so.1")) {
        on_event(ud, "error", "wpe_loader_init failed");
        started(ud, NULL);
        return 1;
    }
    if (egl_mode ? init_egl(pp) != 0 : !wpe_fdo_initialize_shm()) {
        on_event(ud, "error", egl_mode ? "EGL mode could not start (see egl_init)" : "wpe_fdo_initialize_shm failed");
        started(ud, NULL);
        return 1;
    }
    pp->loop = g_main_loop_new(NULL, FALSE);
    pp->exportable = wpe_view_backend_exportable_fdo_create(&exportable_client, pp, width, height);
    if (!pp->exportable) {
        on_event(ud, "error", "wpe_view_backend_exportable_fdo_create failed");
        started(ud, NULL);
        return 1;
    }
    struct wpe_view_backend *backend = wpe_view_backend_exportable_fdo_get_view_backend(pp->exportable);
    wpe_view_backend_add_activity_state(backend, wpe_view_activity_state_visible |
                                                     wpe_view_activity_state_focused |
                                                     wpe_view_activity_state_in_window);
    WebKitWebViewBackend *wk_backend = webkit_web_view_backend_new(backend, NULL, NULL);
    WebKitUserContentManager *ucm = webkit_user_content_manager_new();
    g_signal_connect(ucm, "script-message-received::probe", G_CALLBACK(on_script_message), pp);
    webkit_user_content_manager_register_script_message_handler(ucm, "probe", NULL);
    pp->view = g_object_new(WEBKIT_TYPE_WEB_VIEW, "backend", wk_backend, "user-content-manager", ucm, NULL);
    g_signal_connect(pp->view, "load-failed", G_CALLBACK(on_load_failed), pp);
    g_signal_connect(pp->view, "web-process-terminated", G_CALLBACK(on_web_process_terminated), pp);
    webkit_web_view_load_html(pp->view, html, "http://probe.invalid/");
    started(ud, pp);
    g_main_loop_run(pp->loop);
    on_event(ud, "loop_done", "");
    /* Process exit follows; the view and exportable are left to it. */
    return 0;
}
