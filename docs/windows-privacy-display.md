# Windows privacy mode 2 display settings

An administrator can choose the initial resolution and optional Windows scaling for the virtual display on the controlled computer. The setting has no default value. It does not enable privacy mode or grant permission to use it.

From an elevated PowerShell prompt in the installed RustDesk directory, choose a mode that the Amyuni driver already lists.

```powershell
.\rustdesk.exe --option privacy-mode-display 2560x1440@150
```

Use `WIDTHxHEIGHT` to leave scaling alone. With `WIDTHxHEIGHT@PERCENT`, the last number is Windows display scaling in percent. For example, `3200x2000@175` requires a driver that lists 3200×2000. RustDesk does not add driver modes.

To return to automatic selection, run the following in an elevated Command Prompt.

```cmd
rustdesk.exe --option privacy-mode-display ""
```

The change applies the next time privacy mode 2 creates a single Amyuni display. The existing selection logic handles an empty or invalid setting and resolutions the driver does not advertise. As with automatic matching, the minimum dimensions are 1920×1080.

Scaling is optional and uses an undocumented Windows display interface. RustDesk skips scaling if Windows cannot provide the requested step or the virtual display cannot be identified unambiguously. During normal teardown it attempts to restore the previous scale on the same source if the applied setting is still in effect. A crash or a topology change can prevent this step. Physical display scaling is never targeted.
