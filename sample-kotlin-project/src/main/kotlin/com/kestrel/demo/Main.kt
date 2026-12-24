package com.kestrel.demo

fun main() {
    TaskRegistry.clear()

    val tasks = listOf(
        Task.quick("K-101", "初始化 Tree-sitter Kotlin 语法树解析", Priority.HIGH),
        Task("K-102", "渲染极简深色主题工作台", Priority.MEDIUM, setOf("ui", "theme")),
        Task.quick("K-103", "校验文件读写与工作区树懒加载", Priority.CRITICAL),
        Task("K-104", "准备 Phase 2 极速搜索与内置终端", Priority.LOW, setOf("roadmap"))
    )

    tasks.forEach(TaskRegistry::register)

    val urgentCount = TaskRegistry.filter { it.isUrgent }.size
    println("Kestrel Kotlin Demo 启动，共注册 ${TaskRegistry.all().size} 个任务（其中紧急任务 $urgentCount 个）")

    val runner = TaskRunner(runnerName = "kestrel-engine")
    runner.runBatch(TaskRegistry.all()) { task, result ->
        when (result) {
            is TaskResult.Success -> println("  OK   ${result.value} (${result.durationMs}ms)")
            is TaskResult.Failure -> println("  FAIL ${task.id}: ${result.reason}")
        }
    }
}
