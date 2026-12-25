"""Extract static official ASUS Armoury Crate visual assets (SVG/PNG only; zero EXEs/DLLs/JS)
from the verified local SupersetPackage_Others.zip into assets/asus/.
"""
import io
import zipfile
from pathlib import Path

SRC_ZIP = Path(r"D:\AI\Outputs\armoury-crate-rgbit-investigation\recovered\SupersetPackage_Others_verified_prefix\SupersetPackage_Others.zip")
OUT = Path(__file__).resolve().parents[1] / "assets" / "asus"


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(SRC_ZIP) as z:
        outer_names = z.namelist()

        def extract_from(outer_key, members):
            matches = [n for n in outer_names if outer_key in n.upper() and n.endswith(".zip")]
            if not matches:
                print(f"MISSING OUTER {outer_key}")
                return
            with zipfile.ZipFile(io.BytesIO(z.read(matches[0]))) as inner:
                names = inner.namelist()
                for suffix, dest_name in members:
                    hit = [n for n in names if n.lower().endswith(suffix.lower())]
                    if hit:
                        data = inner.read(hit[0])
                        (OUT / dest_name).write_bytes(data)
                        leaf = hit[0].rsplit("/", 1)[-1]
                        print(f"OK {dest_name:32s} ({len(data):7d} bytes) <- {leaf}")
                    else:
                        print(f"MISSING {dest_name} ({suffix})")

        extract_from("/HTML/ROG FALCHION ACE/", [
            ("layout68/layout68_english_us.svg", "falchion_layout.svg"),
            ("touchbar/touchbar_pic.svg", "falchion_touchbar.svg"),
            ("global/rog/logo/tabbar_logo.png", "logo_rog.png"),
            ("function_icn/aclogo_w.svg", "icn_aura.svg"),
            ("function_icn/key_w.svg", "icn_key.svg"),
            ("function_icn/marco_w.svg", "icn_macro.svg"),
            ("function_icn/mouse_w.svg", "icn_mouse.svg"),
            ("function_icn/launch_w.svg", "icn_launch.svg"),
            ("function_icn/shortcut_w.svg", "icn_shortcut.svg"),
            ("function_icn/media_w.svg", "icn_media.svg"),
            ("function_icn/disable_w.svg", "icn_disable.svg"),
            ("function_icn/default_w.svg", "icn_default.svg"),
            ("function_icn/zoom_w.svg", "icn_zoom.svg"),
            ("function_icn/brightness_w.svg", "icn_brightness.svg"),
        ])

        extract_from("/HTML/ROG GLADIUS III WIRELESS (2.4G)/", [
            ("mouse_pic/p706/p706_pic.svg", "gladius_top.svg"),
            ("mouse_pic/p706/p706_left_pic.svg", "gladius_side.svg"),
            ("mouse_btn/p706/leftbutton_sd.svg", "gladius_btn_left.svg"),
            ("mouse_btn/p706/rightbutton_sd.svg", "gladius_btn_right.svg"),
            ("mouse_btn/p706/backward_sd.svg", "gladius_btn_back.svg"),
            ("mouse_btn/p706/forward_sd.svg", "gladius_btn_fwd.svg"),
            ("mouse_btn/p706/dpiswitch_sd.svg", "gladius_btn_dpi.svg"),
        ])

        extract_from("/HTML/TUF GAMING H3 WIRELESS/", [
            ("audio_btn/headset_n.svg", "icn_headset.svg"),
        ])

        extract_from("/HTML/ALL MB/", [
            ("global/tuf/logo/tabbar_logo.png", "logo_tuf.png"),
            ("global/asus/logo/tabbar_logo.png", "logo_asus.png"),
            ("fc/common/logo/216_roglogo.png", "rog_eye.png"),
            ("mb/common/rgb_header/rgb_header_image.svg", "rgb_header.svg"),
        ])

        extract_from("/HTML/VGA/", [
            ("lighting/asus/lighting_btn/aurasync_n.svg", "fx_aurasync.svg"),
            ("lighting/asus/lighting_btn/static_n.svg", "fx_static.svg"),
            ("lighting/asus/lighting_btn/breathing_n.svg", "fx_breathing.svg"),
            ("lighting/asus/lighting_btn/strobing_n.svg", "fx_strobing.svg"),
            ("lighting/asus/lighting_btn/colorcycle_n.svg", "fx_colorcycle.svg"),
            ("lighting/asus/lighting_btn/rainbow_n.svg", "fx_rainbow.svg"),
            ("lighting/asus/lighting_btn/starrynight_n.svg", "fx_starrynight.svg"),
            ("lighting/asus/lighting_btn/comet_n.svg", "fx_comet.svg"),
            ("lighting/asus/lighting_btn/flashanddash_n.svg", "fx_flashanddash.svg"),
            ("lighting/asus/lighting_btn/musiceffect_n.svg", "fx_music.svg"),
            ("lighting/asus/lighting_btn/battery_mode_n.svg", "fx_battery.svg"),
            ("lighting/asus/lighting_btn/off_n.svg", "fx_off.svg"),
            ("lighting/rog/lighting_btn/cyberpunk_n.svg", "fx_cyberpunk.svg"),
            ("lighting/rog/lighting_btn/interstellar_n.svg", "fx_interstellar.svg"),
            ("lighting/asus/lighting_btn/sunset_n.svg", "fx_sunset.svg"),
            ("lighting/rog/lighting_btn/haze_n.svg", "fx_haze.svg"),
            ("lighting/asus/lighting_btn/matrix_n.svg", "fx_matrix.svg"),
            ("lighting/asus/lighting_btn/ripple_n.svg", "fx_ripple.svg"),
            ("lighting/asus/lighting_btn/recative_n.svg", "fx_reactive.svg"),
        ])


if __name__ == "__main__":
    main()
