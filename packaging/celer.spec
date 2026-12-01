%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}
Name:           celer
Version:        %{package_version}
Release:        1
Summary:        Wayland application launcher, calculator, and currency converter
License:        MIT
URL:            https://github.com/nexryai/celer
Source0:        celer
Source1:        LICENSE
ExclusiveArch:  x86_64
Requires:       gtk-layer-shell >= 0.6.0
Requires:       wl-clipboard

%description
Search installed applications, evaluate arithmetic locally, and convert
currencies using Frankfurter reference rates.

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/%{name}
install -m644 %{SOURCE1} LICENSE

%files
%license LICENSE
%{_bindir}/%{name}
