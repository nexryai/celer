# Celer

Celer is a Rust application launcher for Wayland. It searches installed
applications, evaluates arithmetic locally, and fetches currency reference
rates from Frankfurter when a conversion is requested.

## Development

- Build, format, lint, and test inside Docker. Keep build tools off the host.
- Use the existing desktop libraries for the native interface. Keep network
  requests off the UI thread and keep ordinary app searches local.
- Use focused, SSH-signed commits with `git commit -S`. Push each verified
  commit to the configured origin and keep `Cargo.lock` checked in.
- Preserve the MIT license and keep machine-specific configuration out of Git.
