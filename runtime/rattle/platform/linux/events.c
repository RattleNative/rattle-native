// Rattle has no C unions. Keep SDL_Event's size, alignment and members in SDL's headers.
#include <SDL3/SDL.h>
#include <pango/pango.h>

enum { OTHER, CLOSE, REPAINT, PRESS, RELEASE, NEXT, PREVIOUS, ACTIVATE, CLEAR, BLUR,
       COMMIT, PREEDIT, BACKSPACE, DELETE_NEXT, LEFT, RIGHT, HOME, END, WHEEL, PAGE_UP, PAGE_DOWN, OVERSIZE,
       SELECT_ALL, COPY, CUT, PASTE, DRAG, EXTEND = 256 };

#ifdef RATTLE_PAGED
// The reply stays in the Rattle mailbox. A stale wakeup carries no pointers
// and falls through desktop_wait_ui as OTHER, returning to the mailbox check.
bool desktop_notify_writer(Uint32 type) {
    SDL_Event event;
    SDL_zero(event);
    event.type = type;
    return SDL_PushEvent(&event);
}
#endif

// Copy text before SDL can recycle its event storage. Negative length is never
// returned. Oversized events are rejected whole, without splitting UTF-8.
int desktop_wait_ui(float *x, float *y, unsigned char *bytes, int cap, int *length) {
    SDL_Event event;
    if (!SDL_WaitEvent(&event)) return -1;
    switch (event.type) {
    case SDL_EVENT_QUIT:
    case SDL_EVENT_WINDOW_CLOSE_REQUESTED:
        return CLOSE;
    case SDL_EVENT_WINDOW_EXPOSED:
    case SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED:
        return REPAINT;
    case SDL_EVENT_WINDOW_FOCUS_LOST:
        return BLUR;
    case SDL_EVENT_TEXT_INPUT:
    case SDL_EVENT_TEXT_EDITING: {
        const bool commit = event.type == SDL_EVENT_TEXT_INPUT;
        const char *text = commit ? event.text.text : event.edit.text;
        if (!text) text = "";
        size_t len = SDL_strlen(text);
        if (len > (size_t)cap) return OVERSIZE;
        if (len) SDL_memcpy(bytes, text, len);
        *length = (int)len;
        return commit ? COMMIT : PREEDIT;
    }
    case SDL_EVENT_MOUSE_WHEEL:
        *y = event.wheel.direction == SDL_MOUSEWHEEL_FLIPPED ? -event.wheel.y : event.wheel.y;
        return WHEEL;
    case SDL_EVENT_KEY_DOWN: {
        if (event.key.mod & (SDL_KMOD_ALT | SDL_KMOD_GUI)) return OTHER;
        if (event.key.mod & SDL_KMOD_CTRL) {
#ifdef RATTLE_PAGED
            if (!event.key.repeat && event.key.key == SDLK_S && !(event.key.mod & SDL_KMOD_SHIFT)) return 32;
            if (!event.key.repeat && (event.key.key == SDLK_Z || event.key.key == SDLK_Y))
                return (event.key.key == SDLK_Y || (event.key.mod & SDL_KMOD_SHIFT)) ? 31 : 30;
#endif
            if (event.key.repeat || (event.key.mod & SDL_KMOD_SHIFT)) return OTHER;
            switch (event.key.key) {
            case SDLK_A: return SELECT_ALL;
            case SDLK_C: return COPY;
            case SDLK_X: return CUT;
            case SDLK_V: return PASTE;
            default: return OTHER;
            }
        }
        int extend = event.key.mod & SDL_KMOD_SHIFT ? EXTEND : 0;
        switch (event.key.key) {
#ifdef RATTLE_PAGED
        case SDLK_UP: return 27;
        case SDLK_DOWN: return 28;
#endif
        case SDLK_BACKSPACE: return BACKSPACE;
        case SDLK_DELETE: return DELETE_NEXT;
        case SDLK_LEFT: return LEFT | extend;
        case SDLK_RIGHT: return RIGHT | extend;
        case SDLK_HOME: return HOME | extend;
        case SDLK_END: return END | extend;
        case SDLK_PAGEUP: return PAGE_UP;
        case SDLK_PAGEDOWN: return PAGE_DOWN;
        case SDLK_TAB:
            return event.key.mod & SDL_KMOD_SHIFT ? PREVIOUS : NEXT;
        case SDLK_RETURN:
        case SDLK_KP_ENTER:
#ifndef RATTLE_PAGED
        case SDLK_SPACE:
#endif
            return event.key.repeat ? OTHER : ACTIVATE;
        case SDLK_ESCAPE:
            return CLEAR;
        default:
            return OTHER;
        }
    }
    case SDL_EVENT_MOUSE_MOTION:
        if (!(event.motion.state & SDL_BUTTON_LMASK)) return OTHER;
        *x = event.motion.x;
        *y = event.motion.y;
        return DRAG;
    case SDL_EVENT_MOUSE_BUTTON_DOWN:
    case SDL_EVENT_MOUSE_BUTTON_UP:
        if (event.button.button != SDL_BUTTON_LEFT) return OTHER;
        *x = event.button.x;
        *y = event.button.y;
#ifdef RATTLE_PAGED
        if (event.type == SDL_EVENT_MOUSE_BUTTON_UP && event.button.clicks == 2) return 29;
#endif
        if (event.type == SDL_EVENT_MOUSE_BUTTON_UP) return RELEASE;
        return PRESS | (SDL_GetModState() & SDL_KMOD_SHIFT ? EXTEND : 0);
    default:
        return OTHER;
    }
}

// The original fixed-window POC only understands pointer and window events.
int desktop_wait(float *x, float *y) {
    int length;
    int event = desktop_wait_ui(x, y, NULL, 0, &length);
    if (event >= 0) event &= ~EXTEND;
    return event > RELEASE ? OTHER : event;
}

// PangoLogAttr uses C bit fields. Translate its cursor positions into byte
// offsets for the Rattle editor. A valid UTF-8 field contains at most 512 bytes.
int desktop_boundary(const char *text, int len, int at, bool forward) {
    if (len <= 0 || len > 512 || at < 0 || at > len) return 0;
    PangoLogAttr attrs[513] = {0};
    int count = (int)g_utf8_strlen(text, len);
    pango_get_log_attrs(text, len, -1, NULL, attrs, count + 1);
    int prev = 0;
    const char *p = text;
    for (int i = 0; i < count; ++i, p = g_utf8_next_char(p)) {
        int pos = (int)(p - text);
        if (!attrs[i].is_cursor_position) continue;
        if (forward && pos > at) return pos;
        if (pos < at) prev = pos;
    }
    return forward ? len : prev;
}
