package com.kestrel.demo

import java.time.Instant

enum class Priority(val level: Int, val label: String) {
    LOW(1, "低"),
    MEDIUM(2, "中"),
    HIGH(3, "高"),
    CRITICAL(4, "紧急")
}

sealed interface TaskResult<out T> {
    data class Success<T>(val value: T, val durationMs: Long) : TaskResult<T>
    data class Failure(val reason: String, val recoverable: Boolean = true) : TaskResult<Nothing>
}

data class Task(
    val id: String,
    val title: String,
    val priority: Priority = Priority.MEDIUM,
    val tags: Set<String> = emptySet(),
    val createdAt: Instant = Instant.now()
) {
    companion object {
        fun quick(id: String, title: String, priority: Priority = Priority.MEDIUM): Task =
            Task(id = id, title = title, priority = priority, tags = setOf("quick"))
    }
}

val Task.isUrgent: Boolean
    get() = priority.level >= Priority.HIGH.level

fun Task.summary(): String = "[${priority.label}] $id - $title"
