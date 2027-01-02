include $(TOPDIR)/rules.mk

PKG_NAME:=tyfza1-pon-control
PKG_VERSION:=0.8.4_beta
PKG_RELEASE:=
PKG_LICENSE:=GPL-2.0-or-later
PKG_CONFIG_DEPENDS:=CONFIG_VERSION_NUMBER
TYFZA1_FIRMWARE_VERSION:=$(call qstrip,$(CONFIG_VERSION_NUMBER))

include $(INCLUDE_DIR)/package.mk

define Package/tyfza1-pon-control
  SECTION:=net
  CATEGORY:=Network
  TITLE:=Native RTL9617C PON identity, EPON OAM and ITU OMCI control
  DEPENDS:=+ucode +ucode-mod-fs
endef

# All three daemons are built from the single Rust workspace in ./Cargo.toml.
# The target binaries are static aarch64-musl ELFs linked with rust-lld by
# ./.cargo/config.toml, so no C cross compiler or libuci is involved.
TYFZA1_CARGO?=$(shell command -v cargo)

define Build/Prepare
	rm -rf $(PKG_BUILD_DIR)
	mkdir -p $(PKG_BUILD_DIR)
	$(CP) ./Cargo.toml ./Cargo.lock ./.cargo $(PKG_BUILD_DIR)/
	$(CP) ./omci ./config ./support ./oam ./oamd ./omcid ./identity $(PKG_BUILD_DIR)/
endef

define Build/Compile
	$(if $(TYFZA1_FIRMWARE_VERSION),,$(error CONFIG_VERSION_NUMBER is unset))
	cd $(PKG_BUILD_DIR) && RUSTC="$(dir $(TYFZA1_CARGO))rustc" \
		RUSTFLAGS="-C target-cpu=cortex-a55" \
		TYFZA1_FIRMWARE_VERSION="$(TYFZA1_FIRMWARE_VERSION)" \
		$(TYFZA1_CARGO) build --release --locked --target aarch64-unknown-linux-musl
endef

define Package/tyfza1-pon-control/install
	$(INSTALL_DIR) $(1)/lib/firmware/realtek/rtl9617c
	$(LN) /tmp/tyfza1-factory/rtl9617c/bosa-calibration.bin $(1)/lib/firmware/realtek/rtl9617c/bosa-calibration.bin
	$(INSTALL_DIR) $(1)/lib/firmware/realtek/tyfza1/rtl8852ce
	$(LN) /tmp/tyfza1-factory/tyfza1/rtl8852ce/flash-calibration.bin $(1)/lib/firmware/realtek/tyfza1/rtl8852ce/flash-calibration.bin
	$(INSTALL_DIR) $(1)/lib/firmware/realtek/tyfza1/rtl8192xbe
	$(LN) /tmp/tyfza1-factory/tyfza1/rtl8192xbe/flash-calibration.bin $(1)/lib/firmware/realtek/tyfza1/rtl8192xbe/flash-calibration.bin
	$(INSTALL_DIR) $(1)/usr/sbin
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/target/aarch64-unknown-linux-musl/release/pon-oamd $(1)/usr/sbin/pon-oamd
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/target/aarch64-unknown-linux-musl/release/pon-identity $(1)/usr/sbin/pon-identity
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/target/aarch64-unknown-linux-musl/release/pon-omcid $(1)/usr/sbin/pon-omcid
	$(INSTALL_DIR) $(1)/usr/share/tyfza1
	$(INSTALL_BIN) ./files/factory.uc $(1)/usr/share/tyfza1/factory.uc
	$(INSTALL_BIN) ./files/leds.uc $(1)/usr/share/tyfza1/leds.uc
	$(INSTALL_DATA) ./omci/UPSTREAM $(1)/usr/share/tyfza1/omci-UPSTREAM
endef

$(eval $(call BuildPackage,tyfza1-pon-control))
