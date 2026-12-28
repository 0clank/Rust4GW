// Our own properties of CSS, such as `--part`, in the `style` of a component.

import "react";

declare module "react" {
  interface CSSProperties {
    [name: `--${string}`]: string | number | undefined;
  }
}
