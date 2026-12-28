/** For an address without a page. It brings its own look, because it can stand on every page. */
export function Missing() {
  return (
    <main style={{ padding: "48px 24px", font: "15px/1.5 system-ui, sans-serif", color: "#e8e3f0" }}>
      <h1 style={{ fontSize: 22 }}>There is nothing here</h1>
      <p>
        The address may be old or misspelled. <a style={{ color: "#6fd6bb" }} href="/">Go to the start page</a>
      </p>
    </main>
  );
}
