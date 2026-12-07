export type Task = { id: number; title: string; due: number; done: boolean };

export class Board {
  tasks: Task[] = [];
  private nextId = 1;

  create(title: string, due: number): Task {
    if (title.trim() === "") {
      throw new Error("title required");
    }
    const task = { id: this.nextId++, title, due, done: false };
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

  overdue(today: number): Task[] {
    return this.open().filter((t) => t.due < today).sort((a, b) => a.due - b.due || a.id - b.id);
  }

  open(): Task[] {
    return this.tasks.filter((t) => !t.done);
  }
}
