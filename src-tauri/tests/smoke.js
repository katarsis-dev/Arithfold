(async () => {
  const until = async (probe) => {
    for (let i = 0; i < 200; i++) {
      const error = document.querySelector("[role=alert]");
      if (error) throw Error(error.textContent);
      const result = probe();
      if (result) return result;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
    throw Error("Timeout: " + probe);
  };
  window.qaTheme = window.qaTheme || "Light";
  let step = "start";
  const el = (q) => document.querySelector(q);
  const click = async (label) => {
    step = label;
    const get = () =>
      Array.from(document.querySelectorAll("button:enabled")).find(
        (b) =>
          b.getClientRects().length &&
          (b.innerText.trim().startsWith(label) ||
            b.textContent.trim() === label),
      );
    const parent = {
      Transactions: "Records",
      Balances: "Records",
      Matching: "Reconciliation",
      "Review Queue": "Reconciliation",
      "Historical Replay": "Reconciliation",
    }[label];
    if (parent && !get()) {
      const group = await until(() =>
        [...document.querySelectorAll("button:enabled")].find(
          (b) => b.innerText.trim() === parent,
        ),
      );
      if (group.getAttribute("aria-expanded") === "false") await click(parent);
    }
    step = label;
    (await until(get)).click();
    await new Promise((r) => setTimeout(r, 40));
  };
  const expect = async (text) => {
    step = text;
    await until(() => document.body.innerText.includes(text));
  };
  const capture = async (name) => {
    if (!window.frameWidth) return;
    await until(
      () =>
        innerWidth === window.frameWidth &&
        innerHeight === (innerWidth * 9) / 16,
    );
    if (
      document.querySelector(".app").classList.contains("dark") !==
      (window.qaTheme === "Dark")
    )
      throw Error("Unexpected theme");
    if (document.documentElement.scrollWidth > innerWidth)
      throw Error("overflow " + name);
    await window.__TAURI_INTERNALS__.invoke("finish_smoke", {
      result: "FRAME:" + name + "-" + window.qaTheme.toLowerCase(),
    });
    await new Promise((r) => setTimeout(r, 560));
  };
  const projects = async () => {
    el(".project-trigger").click();
    await click("Manage projects");
  };
  try {
    await click("Help");
    await expect("Six-record walkthrough");
    await expect("CSV and TSV");
    if (document.body.innerText.includes("undefined"))
      throw Error("Missing guide context");
    await click("Close help");
    if (!el(".nav-item:disabled")) throw Error("Project guard missing");
    await click("Settings");
    await click(window.qaTheme);
    if (
      !el(`[aria-label=Theme] button[aria-pressed=true]`)?.innerText.includes(
        window.qaTheme,
      )
    )
      throw Error("Theme mismatch");
    await expect("AGPL-3.0-only");
    if (!document.body.textContent.includes("END OF TERMS AND CONDITIONS"))
      throw Error("Missing AGPL terms");
    const notices = Array.from(document.querySelectorAll("details")).find((d) =>
      d.querySelector("summary").textContent.includes("Third-party"),
    );
    notices.open = true;
    await click("Read offline notices");
    await until(() => notices.textContent.includes("Cargo rusqlite@"));
    notices.open = false;
    await projects();
    await click("New project");
    const create = await until(() =>
      el('[aria-label="Create local project"] form'),
    );
    for (const [name, value] of Object.entries({
      name: "Open source smoke",
      entity: "Synthetic",
      account: "Local",
      start: "2026-01-01",
      end: "2026-01-31",
    }))
      create.elements[name].value = value;
    await click("Create project");
    await until(() => !el('[aria-label="Create local project"]'));
    await expect("Open source smoke");
    const ipc = (request) =>
      window.__TAURI_INTERNALS__.invoke("execute", { request });
    const saved = (await ipc({ op: "list" })).find(
      (p) => p.name === "Open source smoke",
    );
    if (!saved || (await ipc({ op: "view", id: saved.id })).count !== 0)
      throw Error("New project did not persist");
    for (const op of ["import_license", "license_status"]) {
      let rejected = false;
      try {
        await ipc({ op });
      } catch {
        rejected = true;
      }
      if (!rejected) throw Error("Obsolete command available");
    }
    await projects();
    await click("Open fresh demo");
    await expect("Open matching");
    await click("Transactions");
    await until(() => document.querySelectorAll("tbody tr").length === 6);
    await click("Matching");
    await click("Matching rule");
    const config = document.querySelector("input[name=reference]");
    if (
      !config?.checked ||
      !document.querySelector("input[name=movement]")?.checked
    )
      throw Error("Missing published match keys");

    const days = document.querySelector("input[name=days]");
    days.value = "1";
    await click("Test draft");
    await expect("Draft · 0 automatic");
    days.value = "0";
    await click("Close rule settings");
    await click("Preview");
    await expect("1 automatic · 1 review · 1 unmatched");
    await click("Review · IDs");
    await expect("Candidate only");
    await capture("reconcile");
    await click("Run reconciliation");
    await expect("Manual allocation · run 1");
    await click("Historical Replay");
    await click("Compare frozen run");
    await expect("0 changed records");
    await capture("replay");
    await click("Discard comparison");
    await click("Matching");
    await click("Evidence");
    await click("Show evidence");
    await expect("duplicate");
    document.querySelector("[aria-label=Evidence] details").open = true;
    await click("Trace 1");
    await expect("Confirmed · #1");
    await click("Zoom in");
    await expect("125%");
    await click("Zoom out");
    await capture("graph");
    await click("Bank 1");
    await expect("Inbound transfer");
    await click("Close evidence");
    await click("Audit History");
    await expect("automatic");
    await click("Transactions");
    await until(
      () =>
        document.querySelector("tbody tr td:last-child")?.innerText === "0.00",
    );
    await click("Matching");
    await click("Decision by ID");
    const review = el("[name=record]").form;
    review.elements.record.value = "3";
    review.elements.action.value = "resolve";
    review.elements.reason.value = "Timing item";
    await click("Save review");
    await expect("Saved to project history");
    await click("Transactions");
    await expect("Resolved");
    await click("Review Queue");
    await click("Show queue");
    await expect("3 outstanding records");
    await expect("duplicate");
    await capture("exceptions");
    await click("Inspect record 2");
    await expect("Original source");
    await click("Reports");
    await until(() => document.querySelector("input[name=closeReason]"));
    document.querySelector("input[name=closeReason]").value =
      "Reviewed synthetic close";
    await click("Finalize snapshot");
    await expect("Snapshot 1");
    await click("Inspect snapshot");
    await expect("Frozen records");
    await expect("6 selected records");
    document.querySelector("input[type=checkbox]").click();
    await click("Inspect snapshot");
    await expect("4 selected records");
    for (const code of ["xlsx", "pdf"]) {
      const select = el(`option[value=${code}]`).parentElement;
      select.value = code;
      select.dispatchEvent(new Event("change", { bubbles: true }));
      await expect("Export snapshot");
    }
    document.querySelector("input[name=closeReason]").value =
      "Additional entries";
    await click("Reopen run");
    await until(() => document.querySelector("button[data-action=finalize]"));
    await click("Matching");
    const focusRecord = await until(() =>
      document.querySelector("input[name=focusRecord]"),
    );
    focusRecord.closest("details").open = true;
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    ).set.call(focusRecord, "2");
    focusRecord.dispatchEvent(new Event("input", { bubbles: true }));
    await click("Find combinations");
    await expect("2 alternatives found");
    await click("Add link");
    const batch = await until(() =>
      document.querySelector('form[data-links="2"]'),
    );
    for (const [i, right, n] of [
      [0, 5, "-2000"],
      [1, 6, "-500"],
    ]) {
      batch.elements.left[i].value = "2";
      batch.elements.right[i].value = String(right);
      batch.elements.amount[i].value = n;
    }
    batch.elements.reason.value = "Split proof";
    await click("Confirm 2 links");
    await until(() => document.querySelector('form[data-links="1"]'));
    await click("Audit History");
    await expect("split confirmation");
    await click("Reverse decision");
    const undo = document.querySelector("[name=decision]").form;
    undo.elements.decision.value = "2";
    undo.elements.reason.value = "Test full split reversal";
    await click("Review reversal");
    await expect("Reverse decisions 2, 3");
    await click("Record reversal");
    await expect("split reversal");
    await until(() => !el('[aria-label="Reverse a decision"]'));
    const key = await window.__TAURI_INTERNALS__.invoke("execute", {
      request: { op: "list" },
    });
    const project = key.find((p) => p.name === "January close · Synthetic");
    const csv = await window.__TAURI_INTERNALS__.invoke("execute", {
      request: { op: "export", id: project.id },
    });
    if (!csv.includes("10000,10000,0"))
      throw Error("Incorrect allocation export");
    await click("Import records");
    const picker = await until(() =>
      document.querySelector("input[type=file]"),
    );
    const transfer = new DataTransfer();
    transfer.items.add(
      new File(
        [
          "Posted\tCurrency\tValue\tReference\n2026-01-20\tUSD\t18.50\tProof-107",
        ],
        "probe.tsv",
      ),
    );
    picker.files = transfer.files;
    picker.dispatchEvent(new Event("change", { bubbles: true }));
    await until(
      () => document.querySelector("input[name=colamount]")?.value === "value",
    );
    const preset = document.querySelector("select[name=preset]");
    preset.selectedIndex = 1;
    preset.dispatchEvent(new Event("change", { bubbles: true }));
    await until(
      () => document.querySelector("input[name=colamount]")?.value === "amount",
    );
    if (
      document.querySelector("select[name=sign]").value ||
      document.querySelector("input[name=namespace]").value
    )
      throw Error("Unsafe preset");
    preset.selectedIndex = 0;
    preset.dispatchEvent(new Event("change", { bubbles: true }));
    await until(
      () => document.querySelector("input[name=colamount]")?.value === "value",
    );
    const mapping = document.querySelector("select[name=sign]").form;
    mapping.elements.sign.value = "1";
    mapping.elements.side.value = "B";
    mapping.elements.dates.value = "ISO";
    await capture("import");
    await click("Preview file");
    await expect("1 valid");
    await click("Approve mapping");
    await click("Transactions");
    await expect("Proof-107");
    if (el('[aria-label="Reverse a decision"]'))
      throw Error("Stale reversal overlay on Transactions");
    await click("7");
    await expect("probe.tsv");
    await expect("Source values");
    if (!el(".drawer")?.getClientRects().length)
      throw Error("Missing inspector drawer");
    await capture("inspector");
    await click("Close inspector");
    await click("Balances");
    await expect("Unavailable");
    const statement = document.querySelector("input[name=closing]").form;
    statement.elements.currency.value = "USD";
    statement.elements.opening.value = "500";
    statement.elements.closing.value = "603.50";
    statement.elements.reason.value = "Synthetic control";
    await click("Save statement");
    await expect("Synthetic control");
    await until(
      () => document.querySelector("[data-difference]")?.textContent === "0.00",
    );
    await expect("Outstanding");
    await capture("balances");
    await click("Transactions");
    const range = await until(() =>
      document.querySelector("input[name=minimum]"),
    );
    range.closest("details").open = true;
    const dateColumn = document.querySelector('[data-column="date"]');
    dateColumn.click();
    await until(
      () =>
        getComputedStyle(
          document.querySelector(".records-grid th:nth-child(3)"),
        ).display === "none",
    );
    dateColumn.click();
    await until(
      () =>
        getComputedStyle(
          document.querySelector(".records-grid th:nth-child(3)"),
        ).display !== "none",
    );
    range.form.elements.currency.value = "USD";
    range.value = "18.50";
    range.form.elements.maximum.value = "18.50";
    await click("Filter");
    await until(
      () => document.querySelectorAll(".records-grid tbody tr").length === 1,
    );
    await expect("Proof-107");
    await click("Clear filters");
    await until(
      () => document.querySelectorAll(".records-grid tbody tr").length === 7,
    );
    await projects();
    await click("Receivables demo");
    await expect("Open matching");
    await click("Transactions");
    await expect("Invoice");
    await expect("Payment");
    await click("Matching");
    await expect("Receivables are review-only");
    await click("Run reconciliation");
    await expect("Manual allocation · run 1");
    await click("Add link");
    const ar = await until(() =>
      document.querySelector('form[data-links="2"]'),
    );
    for (const [i, right, n] of [
      [0, 2, "6000"],
      [1, 3, "4000"],
    ]) {
      ar.elements.left[i].value = "1";
      ar.elements.right[i].value = String(right);
      ar.elements.amount[i].value = n;
    }
    ar.elements.reason.value = "Verified synthetic receipts";
    await click("Confirm 2 links");
    await until(() => document.querySelector('form[data-links="1"]'));
    await click("Evidence");
    await click("Show evidence");
    await until(() => document.querySelector("details"));
    document.querySelector("[aria-label=Evidence] details").open = true;
    await click("Trace 1");
    await expect("Remaining USD 0.00");
    await expect("Invoice 1");
    await capture("receivable");
    document.title = "Arithfold · Synthetic smoke";
    await new Promise((resolve) => setTimeout(resolve, 2500));
    await window.__TAURI_INTERNALS__.invoke("finish_smoke", { result: "OK" });
  } catch (e) {
    await window.__TAURI_INTERNALS__.invoke("finish_smoke", {
      result:
        step +
        ": " +
        String(e) +
        " | " +
        [...document.querySelectorAll("button")]
          .map((b) =>
            [b.disabled ? "!" : "", b.innerText.trim().slice(0, 25)].join(""),
          )
          .join("|") +
        document.body.innerText.slice(-230),
    });
  }
})();
