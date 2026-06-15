.PHONY: build package clean check-deps version models models-min

BINARY := robo-v2
TARGET := ../../../target/release/$(BINARY)
ASSETS_DIR := ../../../github-editors/zed/assets
CONFIGS_DIR := ../../../configs
MODELS_DIR := ../../../models
VERSION := $(shell grep '^version' Cargo.toml | head -1 | sed 's/.*"\(.*\)"/\1/')
ARCH := $(shell uname -m)
PKG_NAME := robo-v2-$(VERSION)-$(ARCH)
DIST_DIR := dist/$(PKG_NAME)
ZIPFILE := $(PKG_NAME).zip
MODELS_ZIP := robo-v2-models-$(ARCH).zip

version:
	@echo $(VERSION)

build:
	cargo build --release -p robo-app-v2
	@echo "✓ Binary built: $(TARGET)"

check-deps:
	@echo "Shared libraries needed:"
	@ldd $(TARGET) | grep -v linux-vdso || true
	@echo ""
	@echo "Ensure the target machine has (Arch):"
	@echo "  pacman -S libxcb libxkbcommon libxkbcommon-x11 wayland"

package: build
	@rm -rf dist $(ZIPFILE)
	@mkdir -p $(DIST_DIR)/bin $(DIST_DIR)/assets $(DIST_DIR)/.robo/panels
	@cp $(TARGET) $(DIST_DIR)/bin/
	@cp -r $(ASSETS_DIR)/* $(DIST_DIR)/assets/
	@cp -r $(CONFIGS_DIR)/* $(DIST_DIR)/.robo/
	@echo '#!/bin/sh' > $(DIST_DIR)/run.sh
	@echo 'DIR="$$(cd "$$(dirname "$$0")" && pwd)"' >> $(DIST_DIR)/run.sh
	@echo 'export ROBO_ASSETS_DIR="$$DIR/assets"' >> $(DIST_DIR)/run.sh
	@echo 'export ROBO_HOME="$$DIR"' >> $(DIST_DIR)/run.sh
	@echo 'if [ ! -d "$$DIR/models" ]; then echo "[robo-v2] WARNING: models/ not found. Run: unzip robo-v2-models-*.zip"; fi' >> $(DIST_DIR)/run.sh
	@echo 'exec "$$DIR/bin/$(BINARY)" "$$@"' >> $(DIST_DIR)/run.sh
	@chmod +x $(DIST_DIR)/run.sh
	@cd dist && python3 -c "import zipfile,os,pathlib; root=pathlib.Path('$(PKG_NAME)'); z=zipfile.ZipFile('../$(ZIPFILE)','w',zipfile.ZIP_DEFLATED,compresslevel=9); [z.write(p, p) for p in root.rglob('*')]; z.close()"
	@rm -rf dist
	@echo "✓ $(ZIPFILE)"
	@echo ""
	@echo "Deploy:"
	@echo "  unzip $(ZIPFILE) && cd $(PKG_NAME) && ./run.sh"
	@echo ""
	@echo "Models (separate zip, needed for inference):"
	@echo "  make models      # all models (~4G)"
	@echo "  make models-min  # active models only"

models:
	@rm -f $(MODELS_ZIP)
	@cd $(dir $(MODELS_DIR)) && python3 -c "import zipfile,pathlib; root=pathlib.Path('models'); z=zipfile.ZipFile('$(MODELS_ZIP)','w',zipfile.ZIP_DEFLATED,compresslevel=6); [z.write(p, p) for p in root.rglob('*')]; z.close()" && mv $(MODELS_ZIP) $(CURDIR)/
	@echo "✓ $(MODELS_ZIP)  ($(shell ls -lh $(MODELS_ZIP) 2>/dev/null | awk '{print $$5}' || echo '?'))"
	@echo ""
	@echo "Deploy: unzip $(MODELS_ZIP) -d $(PKG_NAME)/"

models-min:
	@rm -f $(MODELS_ZIP)
	@mkdir -p /tmp/robo-models-pack/models/FCN-ResNet18-MHP-640x360 /tmp/robo-models-pack/models/FCN-ResNet18-SUN-RGBD-640x512
	@cp $(MODELS_DIR)/yolo26m-pose-int8.onnx /tmp/robo-models-pack/models/ 2>/dev/null || true
	@cp -r $(MODELS_DIR)/FCN-ResNet18-MHP-640x360/* /tmp/robo-models-pack/models/FCN-ResNet18-MHP-640x360/ 2>/dev/null || true
	@cp -r $(MODELS_DIR)/FCN-ResNet18-SUN-RGBD-640x512/* /tmp/robo-models-pack/models/FCN-ResNet18-SUN-RGBD-640x512/ 2>/dev/null || true
	@cd /tmp/robo-models-pack && python3 -c "import zipfile,pathlib; root=pathlib.Path('models'); z=zipfile.ZipFile('$(MODELS_ZIP)','w',zipfile.ZIP_DEFLATED,compresslevel=6); [z.write(p, p) for p in root.rglob('*')]; z.close()" && mv $(MODELS_ZIP) $(CURDIR)/
	@rm -rf /tmp/robo-models-pack
	@echo "✓ $(MODELS_ZIP)  ($(shell ls -lh $(MODELS_ZIP) 2>/dev/null | awk '{print $$5}' || echo '?'))"
	@echo ""
	@echo "Deploy: unzip $(MODELS_ZIP) -d $(PKG_NAME)/"

clean:
	cargo clean -p robo-app-v2
	@rm -rf dist *.zip
