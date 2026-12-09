import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MarkdownMessage } from "./MarkdownMessage";

describe("MarkdownMessage", () => {
  it("formats headings, lists, emphasis and code", () => {
    const html = renderToStaticMarkup(
      <MarkdownMessage
        text={"### Title\n\n- one\n- two\n\n**bold** and `inline`\n\n```js\nconst a = 1;\n```"}
      />,
    );
    expect(html).toContain("<h3");
    expect(html).toContain("<li");
    expect(html).toContain("<strong");
    expect(html).toContain("<code");
    expect(html).not.toContain("###");
  });

  it("never renders raw HTML", () => {
    const html = renderToStaticMarkup(
      <MarkdownMessage text={"<script>alert(1)</script>"} />,
    );
    expect(html).not.toContain("<script>");
    expect(html).toContain("&lt;script&gt;");
  });

  it("keeps unsafe links inert and renders web links", () => {
    const unsafe = renderToStaticMarkup(
      <MarkdownMessage text={"[click](javascript:alert(1))"} />,
    );
    expect(unsafe).not.toContain("javascript:");
    expect(unsafe).not.toContain("<a ");

    const safe = renderToStaticMarkup(
      <MarkdownMessage text={"[docs](https://example.com/docs)"} />,
    );
    expect(safe).toContain('href="https://example.com/docs"');
  });

  it("renders GFM tables", () => {
    const html = renderToStaticMarkup(
      <MarkdownMessage text={"| a | b |\n|---|---|\n| 1 | 2 |"} />,
    );
    expect(html).toContain("<table");
    expect(html).toContain("<th");
  });
});
