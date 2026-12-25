/* UI-S1.5 probe: the smallest C layer between Rust and WPE WebKit (libwpe + WPEBackend-fdo,
 * exportable view backend). Our own code (MIT, like the crate); WPE is only linked dynamically.
 *
 * probe_run() blocks on the calling thread and runs the GLib default main loop there. The other
 * probe_* calls may come from any thread: they hand their work to that loop.
 *
 * Frames: with wpe_fdo_initialize_shm() the web process renders and the view backend exports
 * each frame as a wl_shm buffer. The bytes are handed to Rust synchronously, then the buffer is
 * released and the next frame is allowed. The other two export paths (a wl_buffer resource for
 * an EGLImage, a dmabuf) are only counted: with SHM mode they are not expected. */

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <wayland-server.h>
#include <wpe/fdo.h>
#include <wpe/unstable/fdo-shm.h>
#include <wpe/webkit.h>

typedef void (*probe_frame_fn)(void *ud, const uint8_t *data, uint32_t width, uint32_t height,
                               uint32_t stride, uint32_t format);
typedef void (*probe_event_fn)(void *ud, const char *kind, const char *text);

struct probe {
    struct wpe_view_backend_exportable_fdo *exportable;
    WebKitWebView *view;
    GMainLoop *loop;
    probe_frame_fn on_frame;
    probe_event_fn on_event;
    void *ud;
};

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
    struct wl_shm_buffer *buf = wpe_fdo_shm_exported_buffer_get_shm_buffer(exported);
    wl_shm_buffer_begin_access(buf);
    p->on_frame(p->ud, wl_shm_buffer_get_data(buf), (uint32_t)wl_shm_buffer_get_width(buf),
                (uint32_t)wl_shm_buffer_get_height(buf), (uint32_t)wl_shm_buffer_get_stride(buf),
                wl_shm_buffer_get_format(buf));
    wl_shm_buffer_end_access(buf);
    wpe_view_backend_exportable_fdo_dispatch_release_shm_exported_buffer(p->exportable, exported);
    wpe_view_backend_exportable_fdo_dispatch_frame_complete(p->exportable);
}

static void export_resource(void *data, struct wl_resource *resource)
{
    struct probe *p = data;
    p->on_event(p->ud, "export", "buffer_resource");
    wpe_view_backend_exportable_fdo_dispatch_release_buffer(p->exportable, resource);
    wpe_view_backend_exportable_fdo_dispatch_frame_complete(p->exportable);
}

static void export_dmabuf(void *data, struct wpe_view_backend_exportable_fdo_dmabuf_resource *res)
{
    struct probe *p = data;
    p->on_event(p->ud, "export", "dmabuf");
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

static void on_load_failed(WebKitWebView *view, WebKitLoadEvent ev, char *uri, GError *err,
                           gpointer data)
{
    (void)view;
    (void)ev;
    (void)uri;
    struct probe *p = data;
    p->on_event(p->ud, "load_failed", err ? err->message : "");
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
    struct probe_task *t = calloc(1, sizeof *t);
    t->probe = p;
    t->kind = 0;
    t->pointer.type = type == 1 ? wpe_input_pointer_event_type_button : wpe_input_pointer_event_type_motion;
    t->pointer.time = now_ms();
    t->pointer.x = x;
    t->pointer.y = y;
    t->pointer.button = button;
    t->pointer.state = state;
    t->pointer.modifiers = state && button == 1 ? wpe_input_pointer_modifier_button1 : 0;
    post(t);
}

void probe_key(struct probe *p, uint32_t keysym, int pressed)
{
    struct probe_task *t = calloc(1, sizeof *t);
    t->probe = p;
    t->kind = 1;
    t->key.time = now_ms();
    t->key.key_code = keysym;
    t->key.pressed = pressed != 0;
    post(t);
}

void probe_resize(struct probe *p, uint32_t width, uint32_t height)
{
    struct probe_task *t = calloc(1, sizeof *t);
    t->probe = p;
    t->kind = 2;
    t->width = width;
    t->height = height;
    post(t);
}

void probe_quit(struct probe *p)
{
    struct probe_task *t = calloc(1, sizeof *t);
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

/* Runs until probe_quit(). `started` gets the handle for the probe_* calls before the loop
 * starts; on a setup error it gets NULL and the reason goes to on_event("error", ...). */
int probe_run(uint32_t width, uint32_t height, const char *html, probe_frame_fn on_frame,
              probe_event_fn on_event, void (*started)(void *ud, struct probe *p), void *ud)
{
    /* Lives until process exit: tasks may still be queued for it when the loop ends. */
    struct probe *pp = calloc(1, sizeof *pp);
    pp->on_frame = on_frame;
    pp->on_event = on_event;
    pp->ud = ud;
    if (!wpe_loader_init("libWPEBackend-fdo-1.0.so.1")) {
        on_event(ud, "error", "wpe_loader_init failed");
        started(ud, NULL);
        return 1;
    }
    if (!wpe_fdo_initialize_shm()) {
        on_event(ud, "error", "wpe_fdo_initialize_shm failed");
        started(ud, NULL);
        return 1;
    }
    pp->loop = g_main_loop_new(NULL, FALSE);
    pp->exportable = wpe_view_backend_exportable_fdo_create(&exportable_client, pp, width, height);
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
