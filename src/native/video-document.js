function (placement) {
  if (window.top !== window) return;
  window.__voltVideoPlacement = placement;
  if (!window.__voltApplyVideoPlacement) {
    window.__voltApplyVideoPlacement = function () {
      const root = document.documentElement;
      if (!root) return;
      const [width, height, x, y, radius] = window.__voltVideoPlacement;
      Object.assign(root.style, {
        width: width + 'px', height: height + 'px', overflow: 'hidden',
        transformOrigin: '0 0', transform: `translate(${-x}px,${-y}px)`,
        clipPath: `inset(0 round ${radius}px)`, backgroundColor: 'transparent'
      });
      if (document.body) document.body.style.overflow = 'hidden';
    };
    document.addEventListener('DOMContentLoaded', window.__voltApplyVideoPlacement, { once: true });
  }
  window.__voltApplyVideoPlacement();
}
