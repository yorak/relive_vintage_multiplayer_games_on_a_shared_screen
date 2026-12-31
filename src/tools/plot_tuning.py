"""Plots the CSV of the tuning tool: plot_tuning.py tuning.csv output_directory"""
import csv, os, sys
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

INK, SOFT, GRID = "#191919", "#666666", "#e6e6e6"
CREW = {2: "#84b9f3", 3: "#519ced", 4: "#257de0", 5: "#1b64be", 6: "#0e3d7e"}  # ordinal ramp
PANELS = [  # column, title, what is better, limits
    ("index", "Index (our equal weighting)", "higher is better", (.6, .9)),
    ("duration", "Duration: closeness to 2 min", "higher is better", (.2, 1)),
    ("late_uncertainty", "Uncertainty, second half", "higher is better", (.4, .8)),
    ("permanence", "Permanence of a lead", "higher is better", (.6, 1)),
    ("balance", "Balance between sides", "higher is better", (.5, 1)),
    ("lead_changes", "Lead changes per match", "lower is better", (0, 5)),
    ("drama", "Drama: comeback by the winner", "should stay above 0", (0, .5)),
    ("strong_wins", "Wins by clearly better bots", "neither chance nor 100%", (.2, 1)),
]

def figure(game, rows, path):
    kept = [r for r in rows if r["kept"] == "1"]
    steps = list(dict.fromkeys(r["label"] for r in kept))
    fig, axes = plt.subplots(2, 4, figsize=(16, 9), facecolor="white")
    for ax, (column, title, better, limits) in zip(axes.flat, PANELS):
        lines = {n: [float(r[column]) for r in kept if int(r["players"]) == n] for n in CREW}
        values = [v for line in lines.values() for v in line]
        low, high = min(limits[0], min(values) - .02), max(limits[1], max(values) + .02)
        for n, line in lines.items():
            ax.plot(range(len(steps)), line, color=CREW[n], lw=2, marker="o", ms=5, label=f"{n} players", clip_on=False)
        ends = {n: line[-1] for n, line in lines.items()}
        for n, y in ends.items():  # name only the lines that end well apart; the legend has the rest
            if all(abs(y - o) > (high - low) * .055 for m, o in ends.items() if m != n):
                ax.annotate(str(n), (len(steps) - 1, y), xytext=(9, 0), textcoords="offset points", va="center", fontsize=9, color=SOFT)
        ax.set_ylim(low, high)
        ax.set_xlim(-.15, len(steps) - .85)
        ax.set_title(title, loc="left", fontsize=11.5, color=INK, pad=20, fontweight="bold")
        ax.text(0, 1.025, better, transform=ax.transAxes, fontsize=9.5, color=SOFT)
        ax.set_xticks(range(len(steps)), [str(i) for i in range(len(steps))])
        ax.grid(axis="y", color=GRID, lw=.8)
        ax.set_axisbelow(True)
        ax.tick_params(colors=SOFT, length=0, labelsize=9.5)
        for side in ax.spines.values():
            side.set_visible(False)
    handles, labels = axes.flat[0].get_legend_handles_labels()
    fig.legend(handles, labels, loc="upper right", bbox_to_anchor=(.985, .985), ncol=5, frameon=False, fontsize=10, labelcolor=SOFT)
    fig.suptitle(f"{game.title().replace('Ii', 'II')}: how the measures moved with each tuning step", x=.03, y=.975, ha="left", fontsize=16, color=INK, fontweight="bold")
    fig.text(.03, .025, "Steps:   " + "     ".join(f"{i}  {s}" for i, s in enumerate(steps)), fontsize=10.5, color=INK)
    fig.subplots_adjust(left=.04, right=.975, top=.84, bottom=.1, wspace=.2, hspace=.38)
    fig.savefig(path, dpi=120)
    plt.close(fig)

if __name__ == "__main__":
    table = list(csv.DictReader(open(sys.argv[1])))
    for game in dict.fromkeys(r["game"] for r in table):
        figure(game, [r for r in table if r["game"] == game], os.path.join(sys.argv[2], f"tuning_{game.split()[0].lower()}.png"))
