# Security Policy

## Supported Versions

Only the latest `0.1.x` release receives security fixes.

## Built-in Security Practices

TermOS is designed to run safely on local workstations and over SSH:

- Private permissions (`0700` directories, `0600` config/state files) with owner/symlink validation on IPC and config reads.
- ANSI/OSC/CSI/BiDi control sequence sanitization for notifications, terminal titles, clipboard entries, and Git previews.
- Two-step confirmation before running any Store install or uninstall command.

## Reporting a Vulnerability

If you discover a security issue, please open a private security advisory on GitHub (or contact the repository maintainer directly) rather than filing a public issue with exploit details. Include reproduction steps and affected version.
