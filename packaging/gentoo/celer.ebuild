EAPI=8

DESCRIPTION="Wayland application launcher, calculator, and currency converter"
HOMEPAGE="https://github.com/nexryai/celer"
SRC_URI="https://nexryai.github.io/celer/downloads/${P}-linux-x86_64.tar.gz"
S="${WORKDIR}"

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"
RESTRICT="strip"
QA_PREBUILT="usr/bin/${PN}"

RDEPEND="
    sys-libs/glibc
    x11-libs/gtk+:3[wayland]
    >=gui-libs/gtk-layer-shell-0.6
    gui-apps/wl-clipboard
"

src_install() {
    dobin "${PN}"
    dodoc LICENSE
}
