// Phosphor Icons (MIT)를 빌드 때 앱에 포함한다. 런타임에 네트워크를 쓰지 않는다.
// 아이콘을 바꾸려면 아래 import 경로를 바꾸거나 같은 이름의 SVG를 src/assets/icons/에 두고 가리키면 된다.
import gearSix from "@phosphor-icons/core/assets/regular/gear-six.svg?raw";
import minus from "@phosphor-icons/core/assets/regular/minus.svg?raw";
import square from "@phosphor-icons/core/assets/regular/square.svg?raw";
import browsers from "@phosphor-icons/core/assets/regular/browsers.svg?raw";
import x from "@phosphor-icons/core/assets/regular/x.svg?raw";
import plus from "@phosphor-icons/core/assets/regular/plus.svg?raw";
import dotsThree from "@phosphor-icons/core/assets/regular/dots-three.svg?raw";
import dotsSixVertical from "@phosphor-icons/core/assets/regular/dots-six-vertical.svg?raw";
import folderOpen from "@phosphor-icons/core/assets/regular/folder-open.svg?raw";

export const icons: Record<string, string> = {
  "gear-six": gearSix,
  minus,
  square,
  browsers,
  x,
  plus,
  "dots-three": dotsThree,
  "dots-six-vertical": dotsSixVertical,
  "folder-open": folderOpen,
};

/** `<i data-icon="name">`을 SVG로 채운다. */
export function hydrate(root: ParentNode = document): void {
  root.querySelectorAll<HTMLElement>("[data-icon]").forEach((node) => {
    node.innerHTML = icons[node.dataset.icon ?? ""] ?? "";
    node.setAttribute("aria-hidden", "true");
  });
}
