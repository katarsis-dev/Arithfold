/// <reference types="vite/client" />
import guide from "../docs/GUIDE.md?raw";
export function Guide() {
  return (
    <article className="guide">
      {guide
        .trim()
        .split(/\r?\n\r?\n/)
        .map((block, i) =>
          block.startsWith("#") ? (
            <h2 key={i}>{block.replace(/^#+ /, "")}</h2>
          ) : (
            <p key={i}>{block}</p>
          ),
        )}
    </article>
  );
}
