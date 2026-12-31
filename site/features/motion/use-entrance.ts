import { type RefObject, useLayoutEffect } from "react";

/**
 * Plays one small motion when the element comes into sight for the first time. The start position belongs to
 * [data-wait] in the style sheet, so the element is complete without a script and with reduced motion.
 */
export function useEntrance(element: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const target = element.current;
    if (!target || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    if (target.getBoundingClientRect().top < innerHeight) return;
    target.dataset.wait = "";
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return;
        delete target.dataset.wait;
        observer.disconnect();
      },
      { rootMargin: "0px 0px -25% 0px" },
    );
    observer.observe(target);
    return () => observer.disconnect();
  }, [element]);
}
