export type Priority = "low" | "normal" | "high";
export type Task = { id: number; title: string; due: number; done: boolean; priority: Priority };

export class Board {
  tasks: Task[] = [];
  private nextId = 1;

  create(title: string, due: number): Task {
    if (title.trim() === "") {
      throw new Error("title required");
    }
    const task: Task = { id: this.nextId++, title, due, done: false, priority: "normal" };
    this.tasks.push(task);
    return task;
  }

  find(id: number): Task {
    const t = this.tasks.find((x) => x.id === id);
    if (!t) {
      throw new Error(`no task ${id}`);
    }
    return t;
  }

  complete(id: number): void {
    this.find(id).done = true;
  }

  setPriority(id: number, priority: string): void {
    if (priority !== "low" && priority !== "normal" && priority !== "high") {
      throw new Error("bad priority");
    }
    this.find(id).priority = priority;
  }

  open(): Task[] {
    return this.tasks.filter((t) => !t.done);
  }
}
