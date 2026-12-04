# Local minifb 0.27 patch

Original MIT/Apache licenses retained. Adds `Window::take_close_request()` to
consume/reset the existing close-request flag without dropping the OS window.
This lets Autofact show a cancellable exit dialog. On macOS windowShouldClose
now defers destruction; an explicit native reset helper clears the request.
Rust Drop remains responsible for final destruction. Application loops must
explicitly break after approval. No changes to drawing or input mappings.

Runtime verification: Linux X11 virtual/Mesa only. Windows, Wayland and macOS
branches are not runtime-certified. This is a small source patch, not a new
browser or UI runtime. Examples removed from the vendored package.

## Windows x64 corrections (native alpha.3)

The original raw-window-handle implementation dereferenced HWND and HINSTANCE
as memory addresses. Both are opaque handle values. That caused an access
violation at WGL startup, reproduced with the Windows PE under Wine. Values are
now passed directly and invalid HWND is reported as HandleError::Unavailable.
CreateWindowExW now uses the same HINSTANCE used to register the window class;
otherwise GWLP_HINSTANCE was zero and glutin WGL could panic.

WM_CLOSE now returns 0 after setting the request flag, rather than reaching
DefWindowProcW and destroying the window before Save/Discard/Cancel. Alt+F4
(WM_SYSKEYDOWN with Alt context) sets the same request flag instead of being
silently swallowed. Rust Drop still destroys the window after approval.

`windows_window_probe` verifies HWND/HINSTANCE values and nonzero module,
repeatable WM_CLOSE and Alt+F4 requests with a live HWND. It and six GUI cycles
(5 WGL/OpenGL 3.3, 1 CPU) were executed under Wine 10/Mesa/Xvfb. That is useful
compatibility evidence, NOT certification of real Windows, physical graphics,
DPI or Wayland/macOS. A Windows/MSVC CI probe and CPU lifecycle job are prepared
separately and have not been remotely run in the workspace session.
