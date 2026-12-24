package com.kestrel.demo

typealias TaskFilter = (Task) -> Boolean

object TaskRegistry {
    private val items = mutableListOf<Task>()

    fun register(task: Task): Task {
        items.add(task)
        return task
    }

    fun all(): List<Task> = items.toList()

    fun findById(id: String): Task? = items.firstOrNull { it.id == id }

    fun filter(predicate: TaskFilter): List<Task> = items.filter(predicate)

    fun clear() {
        items.clear()
    }
}

/**
* 任务定义
*/
class TaskRunner(private val runnerName: String) {
    @Suppress("unused")
    fun <T> execute(task: Task, block: (Task) -> T): TaskResult<T> {
        val startNs = System.nanoTime()
        return try {
            val value = block(task)
            val elapsedMs = (System.nanoTime() - startNs) / 1_000_000
            TaskResult.Success(value = value, durationMs = elapsedMs)
        } catch (ex: Exception) {
            TaskResult.Failure(
                reason = ex.message ?: "[$runnerName] 执行任务 ${task.id} 失败",
                recoverable = ex !is IllegalStateException
            )
        }
    }

    fun runBatch(tasks: List<Task>, onComplete: (Task, TaskResult<String>) -> Unit) {
        tasks
            .sortedByDescending { it.priority.level }
            .forEach { task ->
                val result = execute(task) { current ->
                    "[$runnerName] 已完成: ${current.summary()}"
                }
                onComplete(task, result)
            }
    }
}
